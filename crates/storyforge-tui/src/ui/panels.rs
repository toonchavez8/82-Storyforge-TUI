//! Panels rendering and presentation.

use super::{
    App, Constraint, Focus, Frame, InventoryEntrySource, Layout, LayoutMode, LongRestMode,
    PaneRenderOptions, Rect, ShopMode, ShortRestMode, SpellPreparation, inventory_entry_details,
    inventory_list_text, quest_deadline_warnings, render_pane, render_pane_with_selected_line,
    shop_entry_details, shop_list_text, spellbook_entry_details, spellbook_list_text,
};

/// Splits a body area into a main region and an inventory sidebar.
///
/// The sidebar width follows the requested ratios:
/// - Standard layout: one third of the width.
/// - Compact layout: one half of the width.
/// - Too-small layout: seven eighths of the width.
///
/// The too-small branch is a fallback. The `TooSmall` warning normally
/// renders instead of the body, so this branch is rarely visible.
pub(super) fn inventory_split(area: Rect, mode: LayoutMode) -> [Rect; 2] {
    let inventory_width = match mode {
        LayoutMode::Standard => area.width / 3,
        LayoutMode::Compact => area.width / 2,
        LayoutMode::TooSmall => area.width * 7 / 8,
    };
    let main_width = area.width.saturating_sub(inventory_width);

    Layout::horizontal([
        Constraint::Length(main_width),
        Constraint::Length(inventory_width),
    ])
    .areas(area)
}

/// Splits the body with the full character mirror on the left.
pub(super) fn character_split(area: Rect, mode: LayoutMode) -> [Rect; 2] {
    let character_width = match mode {
        LayoutMode::Standard => area.width / 3,
        LayoutMode::Compact => area.width / 2,
        LayoutMode::TooSmall => area.width / 8,
    };
    let main_width = area.width.saturating_sub(character_width);

    Layout::horizontal([
        Constraint::Length(character_width),
        Constraint::Length(main_width),
    ])
    .areas(area)
}

/// Renders the inventory sidebar with a temporary placeholder item list.
pub(super) fn render_inventory_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Inventory;
    let entries = app.inventory_entries();
    let mut lines = vec![String::new()];
    for (index, item) in entries.iter().enumerate() {
        let marker = if index == app.inventory_selected {
            ">"
        } else {
            " "
        };
        let source = match item.source {
            InventoryEntrySource::StartingKit => "starting",
            InventoryEntrySource::Carried => "carried",
        };
        lines.push(format!(
            "{marker} {} × {} ({source})",
            item.quantity, item.title
        ));
    }
    if entries.is_empty() {
        lines.push("No starting or carried items.".to_owned());
    }
    lines.push(String::new());
    lines.push("[Up/Down] Select  [i] Close".to_owned());

    render_pane(
        frame,
        area,
        "Inventory",
        lines.join("\n"),
        theme,
        focused,
        0,
    );
}

/// Renders starting grants and runtime inventory beside the selected item's details.
pub(super) fn render_inventory_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    let entries = app.inventory_entries();
    render_pane(
        frame,
        list_area,
        "Starting Kit & Inventory",
        inventory_list_text(app, &entries),
        app.theme,
        app.focus == Focus::Inventory,
        0,
    );

    render_pane(
        frame,
        details_area,
        "Item Details",
        inventory_entry_details(app, entries.get(app.inventory_selected)),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
}

/// Renders campaign-authored shops with buy/sell lists and current quote details.
pub(super) fn render_shop_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    render_pane(
        frame,
        list_area,
        match app.shop_mode {
            ShopMode::Buy => "Shop - Buy",
            ShopMode::Sell => "Shop - Sell",
        },
        shop_list_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Offer Details",
        shop_entry_details(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

/// Renders known spells with details and profile-authorized preparation controls.
pub(super) fn render_spellbook_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    render_pane(
        frame,
        list_area,
        "Known Spells",
        spellbook_list_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Spell Details",
        spellbook_entry_details(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

pub(super) fn render_short_rest_screen(frame: &mut Frame, area: Rect, app: &App) {
    let Some(draft) = &app.short_rest else {
        return;
    };
    let hit_dice = app.engine.short_rest_hit_dice_choices();
    let slots = app.engine.short_rest_slot_recovery_options();
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
    if draft.mode != ShortRestMode::Rest {
        render_short_rest_exchange(frame, list_area, details_area, app, draft);
        return;
    }
    let mut lines = Vec::new();
    let cursor = |index| if index == draft.selected { '>' } else { ' ' };
    for dice in hit_dice {
        lines.push(format!(
            "{} Roll d{} Hit Die  ({} remaining)",
            cursor(lines.len()),
            dice.sides,
            dice.available
        ));
    }
    if let Some(options) = &slots {
        for (&level, &available) in &options.available {
            let selected = draft.slots.get(&level).copied().unwrap_or_default();
            lines.push(format!(
                "{} Level {level}  {selected}/{available} selected",
                cursor(lines.len())
            ));
        }
    }
    if !app.engine.short_rest_spell_exchanges().is_empty() {
        lines.push(format!("{} Memorize Spell", cursor(lines.len())));
    }
    render_pane_with_selected_line(
        frame,
        list_area,
        "Rest Choices",
        lines.join("\n"),
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec![
        "Enter  Roll a Hit Die or add a slot".to_owned(),
        "Backspace  Remove a staged slot".to_owned(),
        "R  Finish short rest".to_owned(),
        "Esc  Cancel".to_owned(),
    ];
    if draft.hit_dice > 0 {
        details.insert(0, format!("Hit Dice rolled: {}", draft.hit_dice));
    }
    if let Some(options) = slots {
        details.insert(0, format!("Recovery budget {}", options.budget));
    }
    if let Some(exchange) = &draft.exchange {
        details.push(format!(
            "Exchange {} for {}",
            app.long_rest_spell_title(&exchange.previous),
            app.long_rest_spell_title(&exchange.replacement)
        ));
    }
    if let Some(message) = &app.creation_message {
        details.push(message.clone());
    }
    render_pane(
        frame,
        details_area,
        "Short Rest",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

pub(super) fn render_short_rest_exchange(
    frame: &mut Frame,
    list_area: Rect,
    details_area: Rect,
    app: &App,
    draft: &crate::app::ShortRestDraft,
) {
    let options = app.short_rest_exchange_spells();
    let list = options
        .iter()
        .enumerate()
        .map(|(index, spell)| {
            let cursor = if index == draft.selected { '>' } else { ' ' };
            format!("{cursor} {} (Lv {})", spell.title, spell.level)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let title = if draft.mode == ShortRestMode::PreviousSpell {
        "Prepared Spell to Replace"
    } else {
        "New Prepared Spell"
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        title,
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec!["Enter  Select · Esc  Return".to_owned()];
    if let Some(spell) = options.get(draft.selected) {
        details.extend([
            String::new(),
            spell.title.clone(),
            spell.description.clone(),
        ]);
    }
    render_pane(
        frame,
        details_area,
        "Memorize Spell",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

pub(super) fn render_long_rest_screen(frame: &mut Frame, area: Rect, app: &App) {
    let Some(draft) = &app.long_rest else {
        return;
    };
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
    if draft.mode != LongRestMode::Preparation {
        render_long_rest_exchange(frame, list_area, details_area, app, draft);
        return;
    }
    let options = app.long_rest_spell_options();
    let list = if options.is_empty() {
        "No leveled spells available to prepare.".to_owned()
    } else {
        options
            .iter()
            .enumerate()
            .map(|(index, spell)| {
                let cursor = if index == draft.selected { '>' } else { ' ' };
                let selected = if draft.spells.contains(&spell.id) {
                    'x'
                } else {
                    ' '
                };
                format!("{cursor} [{selected}] {} (Lv {})", spell.title, spell.level)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        "Prepare Spells",
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = Vec::new();
    if let Ok(Some(SpellPreparation::Prepared { capacity })) = app.spellbook_preparation_policy() {
        details.push(format!(
            "Prepared spells {}/{capacity}",
            app.long_rest_preparation_count()
        ));
    }
    details.push("Rest duration 8 hours".to_owned());
    if app.long_rest_cantrip_available() {
        details.push("x  Exchange one cantrip".to_owned());
    }
    if app.long_rest_mastery_available() && draft.mastery_exchange.is_none() {
        details.push("y  Exchange one mastery choice".to_owned());
    }
    if let Some(exchange) = &draft.exchange {
        details.push(format!(
            "Exchange {} for {}",
            app.long_rest_mastery_title(&exchange.previous),
            app.long_rest_mastery_title(&exchange.replacement)
        ));
        details.push("Backspace  Clear exchange".to_owned());
    }
    if let Some(exchange) = &draft.mastery_exchange {
        details.push(format!(
            "Mastery: {} for {}",
            app.long_rest_spell_title(&exchange.previous),
            app.long_rest_spell_title(&exchange.replacement)
        ));
        details.push("Backspace  Clear exchanges".to_owned());
    }
    details.push("Enter  Toggle spell · r  Finish · Esc  Cancel".to_owned());
    details.extend(quest_deadline_warnings(app, 480));
    if let Some(message) = &app.creation_message {
        details.push(message.clone());
    }
    if let Some(spell) = options.get(draft.selected) {
        details.extend([
            String::new(),
            spell.title.clone(),
            spell.description.clone(),
        ]);
    }
    render_pane(
        frame,
        details_area,
        "Long Rest",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

pub(super) fn render_long_rest_exchange(
    frame: &mut Frame,
    list_area: Rect,
    details_area: Rect,
    app: &App,
    draft: &crate::app::LongRestDraft,
) {
    let mastery = matches!(
        draft.mode,
        LongRestMode::PreviousMastery | LongRestMode::ReplacementMastery
    );
    let options: Vec<_> = if mastery {
        app.long_rest_mastery_options()
            .into_iter()
            .map(|option| (option.title, option.description))
            .collect()
    } else {
        app.long_rest_cantrip_options()
            .into_iter()
            .map(|spell| (spell.title.clone(), spell.description.clone()))
            .collect()
    };
    let list = options
        .iter()
        .enumerate()
        .map(|(index, (title, _))| {
            let cursor = if index == draft.selected { '>' } else { ' ' };
            format!("{cursor} {title}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let title = match draft.mode {
        LongRestMode::PreviousCantrip => "Cantrip to Replace",
        LongRestMode::ReplacementCantrip => "New Cantrip",
        LongRestMode::PreviousMastery => "Mastery to Replace",
        LongRestMode::ReplacementMastery => "New Mastery",
        LongRestMode::Preparation => "Prepare Spells",
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        title,
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec!["Enter  Select · Esc  Return".to_owned()];
    if let Some((title, description)) = options.get(draft.selected) {
        details.extend([String::new(), title.clone(), description.clone()]);
    }
    render_pane(
        frame,
        details_area,
        if mastery {
            "Mastery Exchange"
        } else {
            "Cantrip Exchange"
        },
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}
