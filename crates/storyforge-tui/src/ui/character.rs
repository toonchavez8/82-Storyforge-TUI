//! Character rendering and presentation.

use super::{
    AbilityScores, App, Block, Borders, Buffer, Cell, CharacterAggregate, CharacterSheetDefinition,
    Checkbox, CombatTarget, Constraint, DerivedCharacter, Focus, Frame, GameState, Layout,
    LineGauge, Modifier, Paragraph, Position, ProficiencyDomain, Rect, Row, Screen, Scrollbar,
    ScrollbarOrientation, ScrollbarState, SheetFieldDefinition, SheetFieldKind, Style, Table, Text,
    Theme, Widget, Wrap, ability_title, casting_style_title, derive_character_in_state,
    equipment_slot_title, is_persistent_form, render_pane, symbols, wrapped_line_count,
};

/// Renders the full character mirror opened with `c`.
pub(super) fn render_character_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    let state = app.engine.state();
    if let Some(character) = state.character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        render_character_sheet(
            frame,
            area,
            app,
            character,
            &campaign.ruleset.sheet,
            &campaign.ruleset.catalog,
            state,
        );
        return;
    }
    let Some(character) = &app.character else {
        render_pane(
            frame,
            area,
            "Character",
            "\nFinish character creation to open this panel.",
            app.theme,
            true,
            0,
        );
        return;
    };

    let mut lines = vec![
        String::new(),
        format!("{} ({})", character.name, character.pronouns),
        format!(
            "Level {}  HP {}/{}",
            character.level, character.hp, character.hp
        ),
        format!("Casting: {}", casting_style_title(character.casting_style)),
        String::new(),
        "Abilities".to_owned(),
    ];
    for ability in AbilityScores::abilities() {
        let score = character.abilities.get(ability);
        let modifier = storyforge_core::ability_modifier(score);
        lines.push(format!(
            "{} {:>2} ({:+})",
            ability_title(ability),
            score,
            modifier
        ));
    }
    lines.extend([
        String::new(),
        format!("Background: {}", app.creation_title(&character.background)),
        format!("Study: {}", app.creation_title(&character.study_interest)),
        format!(
            "Affiliation: {}",
            app.creation_title(&character.affiliation)
        ),
        format!("Wand: {}", app.creation_title(&character.wand)),
        format!("Companion: {}", app.creation_title(&character.companion)),
        String::new(),
        "[c] Close".to_owned(),
    ]);
    render_pane(
        frame,
        area,
        "Character",
        lines.join("\n"),
        app.theme,
        true,
        app.scroll.character,
    );
}

/// Renders the configured ruleset sheet as a compact dashboard followed by its
/// full sections. The dashboard keeps the values needed during play visible.
pub(super) fn render_character_dashboard(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    character: &CharacterAggregate,
    catalog: &storyforge_core::RulesetCatalog,
) {
    let focused = app.focus == Focus::Character;
    let theme = if focused { app.theme } else { app.theme.dim() };
    let state = app.engine.state();
    let Ok(derived) = derive_character_in_state(character, catalog, state) else {
        render_pane(
            frame,
            area,
            "At a glance",
            "Unable to derive this character from the active ruleset.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    };
    let slots = derived
        .spell_slots
        .iter()
        .filter(|(_, slot)| slot.maximum > 0)
        .map(|(level, slot)| format!("{level}:{}/{}", slot.current, slot.maximum))
        .collect::<Vec<_>>()
        .join(" ");
    let hp = derived_value(&derived, "core.derived.max_hit_points");
    let ac = derived_value(&derived, "core.derived.armor_class");
    let mut status_items = Vec::new();
    if derived.exhaustion_levels > 0 {
        status_items.push(format!("Exhaustion {}", derived.exhaustion_levels));
    }
    if let Some(alignment) = &derived.lunar_alignment {
        status_items.push(format!("Alignment: {alignment}"));
    }
    if !character.features.is_empty() {
        status_items.push(format!("{} features", character.features.len()));
    }
    let statuses = if status_items.is_empty() {
        "None".to_owned()
    } else {
        status_items.join(", ")
    };
    let money = wallet_amount(state.money);
    let dashboard_block = Block::bordered()
        .title("At a glance")
        .border_style(Style::default().fg(theme.accent));
    let dashboard_area = dashboard_block.inner(area);
    frame.render_widget(dashboard_block, area);
    let [gauge_area, details_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(dashboard_area);
    let health = current_hit_points(
        &derived.resources,
        hp,
        app.engine
            .state()
            .player_character
            .as_ref()
            .map(|player| player.hp),
        catalog.exhaustion.as_ref(),
        derived.exhaustion_levels,
    );
    render_health_gauge(frame, gauge_area, theme, health);
    let dashboard = Table::new(
        [
            Row::new([
                Cell::from("Slots"),
                Cell::from(if slots.is_empty() {
                    "-".to_owned()
                } else {
                    slots
                }),
            ]),
            Row::new([Cell::from("Money"), Cell::from(money)]),
            Row::new([
                Cell::from("Level / AC"),
                Cell::from(format!("{} / {ac}", character.total_level())),
            ]),
            Row::new([Cell::from("Statuses"), Cell::from(statuses)]),
        ],
        [Constraint::Length(12), Constraint::Fill(1)],
    )
    .column_spacing(1)
    .style(Style::default().fg(theme.text).bg(theme.background));
    frame.render_widget(dashboard, details_area);
}

/// Renders the complete ruleset sheet opened with `c`.
pub(super) fn render_character_sheet(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) {
    let focused = app.focus == Focus::Character;
    let theme = if focused { app.theme } else { app.theme.dim() };
    if derive_character_in_state(character, catalog, state).is_err() {
        render_pane(
            frame,
            area,
            &sheet.title,
            "Unable to derive this character from the active ruleset.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    }

    render_scrollable_character_sheet(
        frame,
        area,
        app.scroll.character,
        &sheet.title,
        character,
        sheet,
        catalog,
        state,
        theme,
        focused,
    );
}

/// Renders current hit points as a native Ratatui gauge.
pub(super) fn render_health_gauge(
    frame: &mut Frame,
    area: Rect,
    theme: Theme,
    (current, maximum): (i32, i32),
) {
    let ratio = f64::from(current) / f64::from(maximum);
    let percent = u16::try_from(current.saturating_mul(100) / maximum).unwrap_or(100);
    let filled = if ratio <= 0.25 {
        theme.danger
    } else if ratio <= 0.5 {
        theme.accent
    } else {
        theme.success
    };
    let gauge = LineGauge::default()
        .filled_style(Style::default().fg(filled).bg(theme.background))
        .unfilled_style(Style::default().fg(theme.muted).bg(theme.background))
        .filled_symbol(symbols::line::THICK.horizontal)
        .unfilled_symbol(symbols::line::THICK.horizontal)
        .label(format!("HP {current}/{maximum}"))
        .ratio(f64::from(percent.min(100)) / 100.0);
    frame.render_widget(gauge, area);
}

/// Displays current gameplay HP with the ruleset's derived maximum.
pub(super) fn current_hit_points(
    resources: &std::collections::BTreeMap<
        storyforge_core::ContentId,
        storyforge_core::CharacterResource,
    >,
    derived_maximum: i32,
    player_hp: Option<i32>,
    exhaustion_rules: Option<&storyforge_core::ExhaustionRules>,
    exhaustion_level: u8,
) -> (i32, i32) {
    let hit_points = resources
        .iter()
        .find(|(id, _)| id.as_str().ends_with("hit_points") || id.as_str().ends_with("hp"))
        .map(|(_, resource)| resource);
    let normal_maximum =
        hit_points.map_or(derived_maximum.max(1), |resource| resource.maximum.max(1));
    let maximum = exhaustion_rules.map_or(normal_maximum, |rules| {
        rules.maximum_hit_points_at_level(exhaustion_level, normal_maximum)
    });
    let current = player_hp
        .unwrap_or_else(|| hit_points.map_or(maximum, |resource| resource.current))
        .clamp(0, maximum);
    (current, maximum)
}

pub(super) fn wallet_amount(money: storyforge_core::Money) -> String {
    let amount = money.minor_units();
    format!("{amount} base unit{}", if amount == 1 { "" } else { "s" })
}

/// Character summary pane. The full Magic tab will show all nine slot levels,
/// temporary slots, and long-rest recovery; this preview just lists the basics.
pub(super) fn render_character_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Character;
    if app.screen == Screen::Creation {
        render_pane(
            frame,
            area,
            "Character",
            "\nCharacter creation in progress.\nFinish the review to open the character sheet.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    }
    if let Some(character) = app.engine.state().character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        render_character_dashboard(frame, area, app, character, &campaign.ruleset.catalog);
        return;
    }
    let lines = if let Some(character) = &app.character {
        vec![
            String::new(),
            format!("{}  Level {}", character.name, character.level),
            format!("HP {}/{}", character.hp, character.hp),
            format!("Casting: {}", casting_style_title(character.casting_style)),
            String::new(),
            format!(
                "Slots {}",
                character
                    .spellcasting
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.maximum > 0)
                    .map(|(level, slot)| format!(
                        "{}:{}/{}",
                        level + 1,
                        slot.remaining,
                        slot.maximum
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ]
    } else {
        vec![
            String::new(),
            "No character saved yet.".into(),
            "Complete creation to unlock this panel.".into(),
        ]
    };
    render_pane(
        frame,
        area,
        "Character",
        lines.join("\n"),
        theme,
        focused,
        app.scroll.character,
    );
}

pub(super) const SHEET_CANVAS_HEIGHT: u16 = 256;

#[expect(
    clippy::too_many_arguments,
    reason = "The outer sheet renderer receives the frame and the active ruleset view together."
)]
pub(super) fn render_scrollable_character_sheet(
    frame: &mut Frame,
    area: Rect,
    scroll_offset: u16,
    title: &str,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
    theme: Theme,
    focused: bool,
) {
    let border_color = if focused { theme.focus } else { theme.accent };
    let block = Block::default()
        .title(title)
        .title_style(Style::default().fg(border_color))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let canvas_area = Rect::new(0, 0, inner.width, SHEET_CANVAS_HEIGHT);
    let mut canvas = Buffer::empty(canvas_area);
    Block::default()
        .style(Style::default().fg(theme.text).bg(theme.background))
        .render(canvas_area, &mut canvas);
    let content_height = render_sheet_canvas(
        &mut canvas,
        inner.width,
        character,
        sheet,
        catalog,
        state,
        theme,
    );
    let max_scroll = content_height.saturating_sub(inner.height);
    let scroll = scroll_offset.min(max_scroll);
    let target = frame.buffer_mut();
    for y in 0..inner.height {
        let source_y = scroll.saturating_add(y);
        if source_y >= SHEET_CANVAS_HEIGHT {
            break;
        }
        for x in 0..inner.width {
            let Some(source) = canvas.cell(Position::new(x, source_y)).cloned() else {
                continue;
            };
            if let Some(destination) = target.cell_mut(Position::new(inner.x + x, inner.y + y)) {
                *destination = source;
            }
        }
    }
    let mut scrollbar_state = ScrollbarState::new(usize::from(content_height.max(inner.height)))
        .position(usize::from(scroll));
    frame.render_stateful_widget(
        Scrollbar::default().orientation(ScrollbarOrientation::VerticalRight),
        area,
        &mut scrollbar_state,
    );
}

pub(super) fn active_condition_labels(
    state: &GameState,
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    let combat_conditions = state
        .combat
        .as_ref()
        .map_or(&[][..], |combat| combat.conditions.as_slice());
    let world_conditions = state
        .world
        .as_ref()
        .map_or(&[][..], |world| world.timed_conditions.as_slice());
    combat_conditions
        .iter()
        .chain(world_conditions)
        .filter(|condition| {
            condition.target == CombatTarget::Player && condition.rounds_remaining > 0
        })
        .map(|condition| {
            let definition = catalog
                .conditions
                .iter()
                .find(|definition| definition.id == condition.condition);
            let title = definition.map_or_else(
                || condition.condition.to_string(),
                |definition| definition.title.clone(),
            );
            if let Some((bright, dim)) = definition.and_then(|definition| {
                definition.tags.iter().find_map(|tag| match tag {
                    storyforge_core::ConditionTag::EmitsLightRadius {
                        bright_radius_feet,
                        dim_extension_feet,
                    } => Some((*bright_radius_feet, *dim_extension_feet)),
                    _ => None,
                })
            }) {
                return format!("{title} ({bright} ft bright radius, {dim} ft dim beyond)");
            }
            if let Some((bright, dim)) = definition.and_then(|definition| {
                definition.tags.iter().find_map(|tag| match tag {
                    storyforge_core::ConditionTag::EmitsLight {
                        bright_cone_feet,
                        dim_extension_feet,
                    } => Some((*bright_cone_feet, *dim_extension_feet)),
                    _ => None,
                })
            }) {
                return format!("{title} ({bright} ft bright cone, {dim} ft dim beyond)");
            }
            if is_persistent_form(definition) {
                format!("{title} (until restored)")
            } else if definition.is_some_and(|definition| {
                definition
                    .tags
                    .contains(&storyforge_core::ConditionTag::UntilDispelled)
            }) {
                format!("{title} (until dispelled)")
            } else {
                format!("{title} ({} rounds)", condition.rounds_remaining)
            }
        })
        .collect()
}

pub(super) fn render_sheet_canvas(
    canvas: &mut Buffer,
    width: u16,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
    theme: Theme,
) -> u16 {
    let Ok(derived) = derive_character_in_state(character, catalog, state) else {
        Paragraph::new("Unable to derive this character from the active ruleset.")
            .render(Rect::new(0, 0, width, 3), canvas);
        return 3;
    };
    let active_conditions = active_condition_labels(state, catalog);
    let context = SheetRenderContext {
        width,
        character,
        sheet,
        catalog,
        state,
        player_hp: state.player_character.as_ref().map(|player| player.hp),
        scene_conditions: &state.scene_conditions,
        active_conditions,
        derived: &derived,
        theme,
    };
    let mut y = 0;
    y = render_identity_subpanel(canvas, y, &context);
    y = render_equipment_subpanel(canvas, y, &context);
    y = render_abilities_subpanel(canvas, y, &context);
    if sheet.sections.iter().any(|section| {
        section
            .fields
            .iter()
            .any(|field| field.kind == SheetFieldKind::Languages)
    }) {
        y = render_field_subpanel(canvas, y, "Languages", SheetPanel::Languages, &context);
    }
    y = render_spell_slots_subpanel(canvas, y, &context);
    y = render_field_subpanel(canvas, y, "Traits & Features", SheetPanel::Traits, &context);
    y = render_field_subpanel(canvas, y, "Background", SheetPanel::Background, &context);
    render_field_subpanel(canvas, y, "School Life", SheetPanel::SchoolLife, &context)
}

pub(super) struct SheetRenderContext<'a> {
    width: u16,
    character: &'a CharacterAggregate,
    sheet: &'a CharacterSheetDefinition,
    catalog: &'a storyforge_core::RulesetCatalog,
    state: &'a GameState,
    player_hp: Option<i32>,
    scene_conditions: &'a std::collections::BTreeMap<storyforge_core::ContentId, String>,
    active_conditions: Vec<String>,
    derived: &'a DerivedCharacter,
    theme: Theme,
}

pub(super) fn sheet_block(title: &str, theme: Theme) -> Block<'static> {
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

pub(super) fn render_identity_subpanel(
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
pub(super) fn armor_class_badge(armor_class: i32) -> [String; 4] {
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

pub(super) fn render_equipment_subpanel(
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
pub(super) fn render_abilities_subpanel(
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

pub(super) fn render_checkbox_grid(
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

pub(super) fn render_spell_slots_subpanel(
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

pub(super) fn render_field_subpanel(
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

#[derive(Clone, Copy)]
pub(super) enum SheetPanel {
    Equipment,
    Traits,
    Languages,
    Background,
    SchoolLife,
}

pub(super) fn field_belongs_to_panel(field: &SheetFieldDefinition, panel: SheetPanel) -> bool {
    if field.kind == SheetFieldKind::Languages {
        return matches!(panel, SheetPanel::Languages);
    }
    if matches!(
        field.kind,
        SheetFieldKind::Abilities
            | SheetFieldKind::SavingThrows
            | SheetFieldKind::Skills
            | SheetFieldKind::ToolProficiencies
    ) {
        return false;
    }
    let is_health = field.kind == SheetFieldKind::Resource
        && (field.source.ends_with("hit_points") || field.source.ends_with("hp"));
    if is_health {
        return false;
    }
    match panel {
        SheetPanel::Equipment => {
            matches!(field.kind, SheetFieldKind::Wand | SheetFieldKind::Inventory)
        }
        SheetPanel::Traits => field.kind == SheetFieldKind::Features,
        SheetPanel::Languages => field.kind == SheetFieldKind::Languages,
        SheetPanel::Background => {
            field.source.ends_with("background") || field.id.as_str().ends_with("background")
        }
        SheetPanel::SchoolLife => {
            !field_belongs_to_panel(field, SheetPanel::Equipment)
                && !field_belongs_to_panel(field, SheetPanel::Traits)
                && !field_belongs_to_panel(field, SheetPanel::Background)
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "generic sheet field rendering keeps field-kind behavior auditable"
)]
pub(super) fn dynamic_field_lines(
    field: &SheetFieldDefinition,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> Vec<String> {
    if field.source == "knowledge.north_and_daylight" && derived.direction_knowledge.is_none() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    match field.kind {
        SheetFieldKind::Abilities => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let score = derived
                    .ability_scores
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let modifier = derived
                    .ability_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                lines.push(format!(
                    "  {} {:>2} ({modifier:+})",
                    ability.abbreviation, score
                ));
            }
        }
        SheetFieldKind::SavingThrows => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let modifier = derived
                    .saving_throw_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::SavingThrow)
                    .is_some_and(|values| values.contains(&ability.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    ability.title
                ));
            }
        }
        SheetFieldKind::Skills => {
            lines.push(format!("{}:", field.label));
            for skill in &catalog.skills {
                let modifier = derived.skill_modifiers.get(&skill.id).copied().unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::Skill)
                    .is_some_and(|values| values.contains(&skill.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    skill.title
                ));
            }
        }
        SheetFieldKind::ToolProficiencies => {
            lines.push(format!("{}:", field.label));
            let tools = character
                .proficiencies
                .get(&ProficiencyDomain::Tool)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if tools.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(tools.into_iter().map(|tool| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Tool, tool, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Languages => {
            lines.push(format!("{}:", field.label));
            let languages = character
                .proficiencies
                .get(&ProficiencyDomain::Language)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if languages.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(languages.into_iter().map(|language| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Language, language, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Resource => {
            let value = field.source.strip_prefix("resources.").and_then(|value| {
                character
                    .resources
                    .iter()
                    .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                    .map(|(id, _)| id)
                    .and_then(|id| {
                        character
                            .resources
                            .get(id)
                            .or_else(|| derived.resources.get(id))
                    })
                    .or_else(|| {
                        derived
                            .resources
                            .iter()
                            .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                            .map(|(_, resource)| resource)
                    })
            });
            lines.push(format!(
                "{}: {}",
                field.label,
                value.map_or_else(
                    || "-".to_owned(),
                    |resource| { format!("{}/{}", resource.current, resource.maximum) }
                )
            ));
        }
        SheetFieldKind::Features => {
            let values = if field.source == "progression.classes" {
                character
                    .classes
                    .iter()
                    .map(|class| {
                        format!(
                            "{} {}",
                            content_title(&class.class_id, catalog),
                            class.level
                        )
                    })
                    .collect::<Vec<_>>()
            } else {
                character
                    .features
                    .iter()
                    .map(|feature| {
                        catalog
                            .features
                            .iter()
                            .find(|definition| &definition.id == feature)
                            .map_or_else(
                                || content_title(feature, catalog),
                                |definition| {
                                    format!("{} - {}", definition.title, definition.description)
                                },
                            )
                    })
                    .collect::<Vec<_>>()
            };
            lines.push(format!("{}:", field.label));
            if values.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(values.into_iter().map(|value| format!("  - {value}")));
            }
        }
        SheetFieldKind::Wand => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            let details = character
                .selections
                .iter()
                .flat_map(|(category, options)| {
                    options.iter().filter_map(|option_id| {
                        catalog.options.iter().find(|option| {
                            &option.id == option_id && category.as_str().ends_with("wand")
                        })
                    })
                })
                .flat_map(|option| {
                    option
                        .values
                        .iter()
                        .map(|(key, value)| format!("{key}: {}", format_rule_value(value)))
                })
                .collect::<Vec<_>>();
            lines.push(format!(
                "{}: {}{}",
                field.label,
                value,
                if details.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", details.join(", "))
                }
            ));
        }
        SheetFieldKind::Text
        | SheetFieldKind::Number
        | SheetFieldKind::Familiar
        | SheetFieldKind::Schedule => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            lines.push(format!("{}: {}", field.label, value));
        }
        SheetFieldKind::Inventory => {
            lines.push(format!("{}:", field.label));
            lines.push(format!("  Wallet: {}", wallet_amount(state.money)));
            lines.extend(character_inventory_lines(character, state, catalog));
        }
        SheetFieldKind::Spellcasting => {
            let ability = character
                .spellcasting
                .casting_ability
                .as_ref()
                .map_or_else(|| "-".to_owned(), ToString::to_string);
            lines.push(format!("{}: {}", field.label, ability));
        }
    }
    lines
}

pub(super) fn inventory_lines(
    items: &[storyforge_core::ContentId],
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    if items.is_empty() {
        return vec!["  None recorded.".to_owned()];
    }

    let mut grouped = Vec::<(storyforge_core::ContentId, usize)>::new();
    for item in items {
        if let Some(index) = grouped.iter().position(|(candidate, _)| candidate == item) {
            grouped[index].1 += 1;
        } else {
            grouped.push((item.clone(), 1));
        }
    }

    grouped
        .into_iter()
        .map(|(item, quantity)| {
            let title = content_title(&item, catalog);
            if quantity == 1 {
                format!("  - {title}")
            } else {
                format!("  - {quantity} × {title}")
            }
        })
        .collect()
}

pub(super) fn character_inventory_lines(
    character: &CharacterAggregate,
    state: &GameState,
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    let mut lines = if character.inventory.is_empty() {
        Vec::new()
    } else {
        inventory_lines(&character.inventory, catalog)
    };
    for (item, quantity) in state.inventory.stacks() {
        let title = content_title(item, catalog);
        lines.push(if *quantity == 1 {
            format!("  - {title}")
        } else {
            format!("  - {quantity} × {title}")
        });
    }
    for instance in state.inventory.unique_items().values() {
        let title = instance
            .custom_name
            .clone()
            .unwrap_or_else(|| content_title(&instance.definition_id, catalog));
        let equipped_slot = if state
            .equipment
            .equipped_in(storyforge_core::EquipmentSlot::OffhandWeapon)
            == Some(instance.instance_id)
        {
            Some(storyforge_core::EquipmentSlot::OffhandWeapon)
        } else {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
                .and_then(|item| item.inventory.as_ref())
                .and_then(|profile| profile.equipment_slot)
                .filter(|slot| state.equipment.equipped_in(*slot) == Some(instance.instance_id))
        };
        let mut details = Vec::new();
        if let Some(slot) = equipped_slot {
            details.push(format!("equipped: {}", equipment_slot_title(slot)));
        }
        if state
            .equipment
            .attuned_items()
            .contains(&instance.instance_id)
        {
            details.push("attuned".to_owned());
        }
        lines.push(if details.is_empty() {
            format!("  - {title}")
        } else {
            format!("  - {title} ({})", details.join(", "))
        });
    }
    if lines.is_empty() {
        lines.push("  None recorded.".to_owned());
    }
    lines
}

pub(super) fn appearance_display(
    character: &CharacterAggregate,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    let mut appearance = character
        .transformed_appearance
        .clone()
        .unwrap_or_else(|| "Original".to_owned());
    for (condition, description) in state.appearance_conditions(catalog) {
        let title = catalog
            .conditions
            .iter()
            .find(|entry| entry.id == condition)
            .map_or(condition.as_str(), |entry| entry.title.as_str());
        appearance.push_str(" · ");
        appearance.push_str(description.as_deref().unwrap_or(title));
    }
    appearance
}

pub(super) fn resolve_source(
    source: &str,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    if source == "identity.name" {
        return character.identity.name.clone();
    }
    if source == "identity.pronouns" {
        return character.identity.pronouns.clone();
    }
    if source == "identity.age" {
        return character
            .age
            .current_years(catalog.aging_year_days)
            .map_or_else(
                || {
                    if character.age.temporary_years() == 0 {
                        "Unknown".into()
                    } else {
                        format!(
                            "Unknown + {} magical years",
                            character.age.temporary_years()
                        )
                    }
                },
                |years| years.to_string(),
            );
    }
    if source == "identity.appearance" {
        return appearance_display(character, catalog, state);
    }
    if source == "identity.size" {
        return format!("{:?}", derived.size);
    }
    if source == "capacity.carry" || source == "capacity.push_drag_lift" {
        return derived.carrying.map_or_else(
            || "Not configured".to_owned(),
            |limits| {
                let half_pounds = if source == "capacity.carry" {
                    limits.carry_half_pounds
                } else {
                    limits.push_drag_lift_half_pounds
                };
                if half_pounds % 2 == 0 {
                    format!("{} lb", half_pounds / 2)
                } else {
                    format!("{}.5 lb", half_pounds / 2)
                }
            },
        );
    }
    if source == "knowledge.north_and_daylight" {
        return direction_knowledge_display(derived.direction_knowledge);
    }
    if source == "movement.swimming_speed" {
        return derived
            .swimming_speed
            .map_or_else(|| "None".to_owned(), |speed| format!("{speed} ft"));
    }
    if source == "progression.experience" {
        let next_threshold = character
            .total_level()
            .checked_add(1)
            .and_then(|level| catalog.experience.threshold_for_level(level));
        return next_threshold.map_or_else(
            || format!("{} XP", character.experience),
            |threshold| format!("{} / {threshold} XP", character.experience),
        );
    }
    if let Some(category) = source.strip_prefix("choices.") {
        let Ok(category) = storyforge_core::ContentId::new(category) else {
            return "-".to_owned();
        };
        return character
            .selections
            .get(&category)
            .map(|values| {
                values
                    .iter()
                    .map(|value| content_title(value, catalog))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "-".to_owned());
    }
    if let Some(key) = source.strip_prefix("extensions.") {
        return character
            .extensions
            .get(key)
            .map_or_else(|| "-".to_owned(), format_rule_value);
    }
    if let Some(key) = source.strip_prefix("derived.")
        && let Ok(id) = storyforge_core::ContentId::new(key)
    {
        return derived
            .values
            .get(&id)
            .map_or_else(|| "-".to_owned(), ToString::to_string);
    }
    "-".to_owned()
}

pub(super) fn direction_knowledge_display(
    knowledge: Option<storyforge_core::DirectionKnowledge>,
) -> String {
    knowledge.map_or_else(
        || "-".to_owned(),
        |knowledge| {
            let timing = knowledge.next_solar_event.map_or_else(
                || "solar times not configured".to_owned(),
                |timing| {
                    let event = match timing.event {
                        storyforge_core::SolarEvent::Sunrise => "sunrise",
                        storyforge_core::SolarEvent::Sunset => "sunset",
                    };
                    format!(
                        "{}h {:02}m until {event}",
                        timing.minutes_until / 60,
                        timing.minutes_until % 60
                    )
                },
            );
            format!("North known, {timing}")
        },
    )
}

pub(super) fn id(value: &str) -> storyforge_core::ContentId {
    storyforge_core::ContentId::new(value).expect("built-in derived ID should be valid")
}

pub(super) fn derived_value(derived: &DerivedCharacter, value: &str) -> i32 {
    derived.values.get(&id(value)).copied().unwrap_or(0)
}

pub(super) fn content_title(
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .map(|item| item.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| &option.id == id)
                .map(|option| option.title.clone())
        })
        .or_else(|| {
            catalog
                .features
                .iter()
                .find(|feature| &feature.id == id)
                .map(|feature| feature.title.clone())
        })
        .or_else(|| {
            catalog
                .classes
                .iter()
                .find(|class| &class.id == id)
                .map(|class| class.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

pub(super) fn proficiency_title(
    domain: ProficiencyDomain,
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    if domain == ProficiencyDomain::Language {
        let language = id.as_str().rsplit('.').next().unwrap_or(id.as_str());
        return language
            .split('-')
            .map(|word| {
                let mut characters = word.chars();
                characters.next().map_or_else(String::new, |first| {
                    format!(
                        "{}{}",
                        first.to_uppercase().collect::<String>(),
                        characters.as_str()
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    if domain == ProficiencyDomain::Tool {
        return catalog
            .items
            .iter()
            .find(|item| &item.id == id)
            .map_or_else(|| id.to_string(), |item| item.title.clone());
    }
    let grants_proficiency = |effects: &[storyforge_core::AtomicEffect]| {
        effects.iter().any(|effect| {
            matches!(effect, storyforge_core::AtomicEffect::GrantProficiency { domain: effect_domain, id: effect_id } if *effect_domain == domain && effect_id == id)
        })
    };
    catalog
        .features
        .iter()
        .find(|feature| grants_proficiency(&feature.effects))
        .map(|feature| feature.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| grants_proficiency(&option.effects))
                .map(|option| option.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

pub(super) fn format_rule_value(value: &storyforge_core::RuleValue) -> String {
    match value {
        storyforge_core::RuleValue::Text(value) => value.clone(),
        storyforge_core::RuleValue::Integer(value) => value.to_string(),
        storyforge_core::RuleValue::Boolean(value) => value.to_string(),
        storyforge_core::RuleValue::Id(value) => value.to_string(),
        storyforge_core::RuleValue::List(values) => values
            .iter()
            .map(format_rule_value)
            .collect::<Vec<_>>()
            .join(", "),
    }
}
