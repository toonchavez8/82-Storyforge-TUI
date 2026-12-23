//! Character rendering and presentation.

use super::{
    AbilityScores, App, Block, Borders, Buffer, Cell, CharacterAggregate, CharacterSheetDefinition,
    CombatTarget, Constraint, Focus, Frame, GameState, Layout, LineGauge, Position, Rect, Row,
    Screen, Scrollbar, ScrollbarOrientation, ScrollbarState, Style, Table, Theme, ability_title,
    casting_style_title, derive_character_in_state, is_persistent_form, render_pane, symbols,
};
mod fields;
mod formatting;
mod panels;
mod sheet;
pub(super) use fields::{SheetPanel, dynamic_field_lines, field_belongs_to_panel};
#[cfg(test)]
pub(super) use formatting::inventory_lines;
pub(super) use formatting::{
    character_inventory_lines, content_title, derived_value, format_rule_value, id,
    proficiency_title, resolve_source,
};
#[cfg(test)]
pub(super) use panels::armor_class_badge;
pub(super) use panels::{
    render_abilities_subpanel, render_equipment_subpanel, render_field_subpanel,
    render_identity_subpanel, render_spell_slots_subpanel,
};
use ratatui::widgets::Widget;
pub(super) use sheet::{SheetRenderContext, render_sheet_canvas};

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
