//! Render the individual sections of the character sheet.

use ratatui::widgets::Widget;

use super::super::{
    Block, Buffer, Cell, Checkbox, Constraint, Modifier, Paragraph, ProficiencyDomain, Rect, Row,
    Style, Table, Text, Theme, Wrap, wrapped_line_count,
};
use super::{
    SheetPanel, SheetRenderContext, current_hit_points, derived_value, dynamic_field_lines,
    field_belongs_to_panel, proficiency_title,
};

pub(in crate::ui) fn sheet_block(title: &str, theme: Theme) -> Block<'static> {
    Block::bordered()
        .title(title.to_owned())
        .title_style(
            Style::default()
                .fg(theme.primary)
                .add_modifier(Modifier::BOLD),
        )
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.background))
}

pub(in crate::ui) fn render_identity_subpanel(
    canvas: &mut Buffer,
    y: u16,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let right = context
        .sheet
        .sections
        .first()
        .map_or_else(Vec::new, |section| {
            section
                .fields
                .iter()
                .flat_map(|field| {
                    dynamic_field_lines(
                        field,
                        context.character,
                        context.derived,
                        context.catalog,
                        context.state,
                    )
                })
                .collect::<Vec<_>>()
        });
    let (current_hp, maximum_hp) = current_hit_points(
        &context.derived.resources,
        derived_value(context.derived, "core.derived.max_hit_points"),
        context.player_hp,
        context.catalog.exhaustion.as_ref(),
        context.derived.exhaustion_levels,
    );
    let mut left =
        armor_class_badge(derived_value(context.derived, "core.derived.armor_class")).to_vec();
    left.extend([
        format!("★ LEVEL {}", context.character.total_level()),
        format!("HP {current_hp}/{maximum_hp}"),
    ]);
    left.extend(context.scene_conditions.values().cloned());
    left.extend(context.active_conditions.iter().cloned());
    let row_count = left.len().max(right.len());
    let rows = (0..row_count)
        .map(|index| {
            Row::new([
                Cell::from(left.get(index).map_or("", String::as_str))
                    .style(Style::default().fg(context.theme.primary).bold()),
                Cell::from(right.get(index).map_or("", String::as_str)),
            ])
        })
        .collect::<Vec<_>>();
    let height = u16::try_from(row_count)
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let table = Table::new(rows, [Constraint::Percentage(38), Constraint::Fill(1)])
        .block(sheet_block("Identity", context.theme))
        .style(
            Style::default()
                .fg(context.theme.text)
                .bg(context.theme.background),
        );
    table.render(Rect::new(0, y, context.width, height), canvas);
    y.saturating_add(height)
}

/// Keeps Armor Class visually prominent with a shield badge in text-only terminals.
pub(in crate::ui) fn armor_class_badge(armor_class: i32) -> [String; 4] {
    let value = armor_class.to_string();
    let interior_width = "⛨ AC"
        .chars()
        .count()
        .max(value.chars().count())
        .saturating_add(2);
    let border = "─".repeat(interior_width);

    [
        format!("╭{border}╮"),
        format!("│{:^interior_width$}│", "⛨ AC"),
        format!("│{value:^interior_width$}│"),
        format!("╰{border}╯"),
    ]
}

pub(in crate::ui) fn render_equipment_subpanel(
    canvas: &mut Buffer,
    y: u16,
    context: &SheetRenderContext<'_>,
) -> u16 {
    render_field_subpanel(canvas, y, "Equipment", SheetPanel::Equipment, context)
}

#[expect(
    clippy::too_many_lines,
    reason = "The abilities panel keeps its three related Ratatui tables together."
)]
pub(in crate::ui) fn render_abilities_subpanel(
    canvas: &mut Buffer,
    y: u16,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let tool_entries = context
        .character
        .proficiencies
        .get(&ProficiencyDomain::Tool)
        .into_iter()
        .flatten()
        .map(|tool| {
            (
                proficiency_title(ProficiencyDomain::Tool, tool, context.catalog),
                true,
            )
        })
        .collect::<Vec<_>>();
    let tool_panel_height = if tool_entries.is_empty() {
        0
    } else {
        u16::try_from(tool_entries.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2)
    };
    let outer_height = 22_u16.saturating_add(tool_panel_height);
    let outer = Rect::new(0, y, context.width, outer_height);
    let block = sheet_block("Abilities & Proficiencies", context.theme);
    let inner = block.inner(outer);
    block.render(outer, canvas);

    let abbreviations = context
        .catalog
        .abilities
        .iter()
        .map(|ability| Cell::from(ability.abbreviation.clone()))
        .collect::<Vec<_>>();
    let scores = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            Cell::from(
                context
                    .character
                    .abilities
                    .get(&ability.id)
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect::<Vec<_>>();
    let modifiers = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            Cell::from(
                context
                    .derived
                    .ability_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect::<Vec<_>>();
    let mut score_row = vec![
        Cell::from("Score").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    score_row.extend(scores);
    let mut modifier_row = vec![
        Cell::from("Modifier").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    modifier_row.extend(modifiers);
    let mut ability_row = vec![
        Cell::from("Ability").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    ability_row.extend(abbreviations);
    let mut score_widths = vec![Constraint::Length(10)];
    score_widths.extend(std::iter::repeat_n(
        Constraint::Ratio(
            1,
            u32::try_from(context.catalog.abilities.len().max(1)).unwrap_or(u32::MAX),
        ),
        context.catalog.abilities.len(),
    ));
    Table::new(
        [
            Row::new(ability_row),
            Row::new(score_row),
            Row::new(modifier_row),
        ],
        score_widths,
    )
    .block(sheet_block("Ability Scores", context.theme))
    .style(
        Style::default()
            .fg(context.theme.text)
            .bg(context.theme.background)
            .add_modifier(Modifier::DIM),
    )
    .render(Rect::new(inner.x, inner.y, inner.width, 5), canvas);

    let saving_entries = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            let checked = context
                .character
                .proficiencies
                .get(&ProficiencyDomain::SavingThrow)
                .is_some_and(|values| values.contains(&ability.id));
            (
                format!(
                    "{:+} {}",
                    context
                        .derived
                        .saving_throw_modifiers
                        .get(&ability.id)
                        .copied()
                        .unwrap_or_default(),
                    ability.abbreviation
                ),
                checked,
            )
        })
        .collect::<Vec<_>>();
    render_checkbox_grid(
        canvas,
        Rect::new(inner.x, inner.y + 5, inner.width, 4),
        "Saving Throws",
        &saving_entries,
        3,
        context.theme,
    );

    let skill_entries = context
        .catalog
        .skills
        .iter()
        .map(|skill| {
            let checked = context
                .character
                .proficiencies
                .get(&ProficiencyDomain::Skill)
                .is_some_and(|values| values.contains(&skill.id));
            (
                format!(
                    "{:+} {}",
                    context
                        .derived
                        .skill_modifiers
                        .get(&skill.id)
                        .copied()
                        .unwrap_or_default(),
                    skill.title
                ),
                checked,
            )
        })
        .collect::<Vec<_>>();
    render_checkbox_grid(
        canvas,
        Rect::new(inner.x, inner.y + 9, inner.width, 11),
        "Wizarding Skills",
        &skill_entries,
        2,
        context.theme,
    );

    if !tool_entries.is_empty() {
        render_checkbox_grid(
            canvas,
            Rect::new(inner.x, inner.y + 20, inner.width, tool_panel_height),
            "Tool Proficiencies",
            &tool_entries,
            1,
            context.theme,
        );
    }

    y.saturating_add(outer_height)
}

pub(in crate::ui) fn render_checkbox_grid(
    canvas: &mut Buffer,
    area: Rect,
    title: &str,
    entries: &[(String, bool)],
    column_count: usize,
    theme: Theme,
) {
    let block = sheet_block(title, theme);
    let inner = block.inner(area);
    block.render(area, canvas);
    if inner.width == 0 || inner.height == 0 || entries.is_empty() {
        return;
    }
    let columns = column_count.max(1);
    let rows = entries.len().div_ceil(columns).max(1);
    let column_width = inner.width / u16::try_from(columns).unwrap_or(u16::MAX);
    for (index, (label, checked)) in entries.iter().enumerate() {
        let column = index / rows;
        let row = index % rows;
        if column >= columns || row >= usize::from(inner.height) {
            continue;
        }
        let x = inner.x + column_width.saturating_mul(u16::try_from(column).unwrap_or(u16::MAX));
        let width = if column + 1 == columns {
            inner.right().saturating_sub(x)
        } else {
            column_width
        };
        Checkbox::new(label.as_str(), *checked)
            .checked_symbol("[x] ")
            .unchecked_symbol("[ ] ")
            .label_style(Style::default().fg(theme.text).add_modifier(Modifier::DIM))
            .checkbox_style(Style::default().fg(if *checked { theme.success } else { theme.muted }))
            .render(
                Rect::new(
                    x,
                    inner.y + u16::try_from(row).unwrap_or(u16::MAX),
                    width,
                    1,
                ),
                canvas,
            );
    }
}

pub(in crate::ui) fn render_spell_slots_subpanel(
    canvas: &mut Buffer,
    y: u16,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let mut entries = Vec::new();
    for (level, resource) in &context.derived.spell_slots {
        let maximum = usize::try_from(resource.maximum.max(0)).unwrap_or(0);
        let available = usize::try_from(resource.current.max(0))
            .unwrap_or(0)
            .min(maximum);
        for slot in 0..maximum {
            entries.push((format!("Level {level} slot {}", slot + 1), slot < available));
        }
    }
    let rows = entries.len().div_ceil(2).max(1);
    let height = u16::try_from(rows).unwrap_or(u16::MAX).saturating_add(2);
    render_checkbox_grid(
        canvas,
        Rect::new(0, y, context.width, height),
        "Spell Slots",
        &entries,
        2,
        context.theme,
    );
    y.saturating_add(height)
}

pub(in crate::ui) fn render_field_subpanel(
    canvas: &mut Buffer,
    y: u16,
    title: &str,
    panel: SheetPanel,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let fields = context
        .sheet
        .sections
        .iter()
        .skip(1)
        .flat_map(|section| section.fields.iter())
        .filter(|field| field_belongs_to_panel(field, panel))
        .collect::<Vec<_>>();
    let mut lines = Vec::new();
    for field in fields {
        lines.extend(dynamic_field_lines(
            field,
            context.character,
            context.derived,
            context.catalog,
            context.state,
        ));
    }
    if lines.is_empty() {
        lines.push("None recorded.".to_owned());
    }
    let text = Text::from(lines.join("\n"));
    let content_height = wrapped_line_count(&text, context.width.saturating_sub(2));
    let height = content_height.saturating_add(2).max(3);
    Paragraph::new(text)
        .block(sheet_block(title, context.theme))
        .style(
            Style::default()
                .fg(context.theme.text)
                .bg(context.theme.background),
        )
        .wrap(Wrap { trim: true })
        .render(Rect::new(0, y, context.width, height), canvas);
    y.saturating_add(height)
}
