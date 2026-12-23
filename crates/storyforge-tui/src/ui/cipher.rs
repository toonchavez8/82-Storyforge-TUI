//! Cipher rendering and presentation.

use super::{
    App, CipherField, CipherOption, Constraint, Frame, Layout, PaneRenderOptions, Rect,
    foresight_story_hint, inspiration_text, render_pane, render_pane_with_selected_line,
};

pub(super) fn render_cipher_screen(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(pending) = &app.pending_inspiration {
        render_pane(
            frame,
            area,
            "Heroic Inspiration",
            inspiration_text(pending),
            app.theme,
            true,
            0,
        );
        return;
    }
    if app.cipher_editing.is_some() {
        render_pane(
            frame,
            area,
            "Write a cipher",
            render_cipher_actions(app),
            app.theme,
            true,
            u16::MAX,
        );
        return;
    }
    let [list, preview] =
        Layout::vertical([Constraint::Percentage(35), Constraint::Fill(1)]).areas(area);
    let labels = cipher_labels(app)
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let marker = if index == app.cipher_selected {
                ">"
            } else {
                " "
            };
            format!("{marker} {label}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    render_pane_with_selected_line(
        frame,
        list,
        "Ciphers",
        labels,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(app.cipher_selected),
        },
    );
    let text = cipher_preview(app)
        .unwrap_or_else(|| "Choose Write a cipher to create a message.".to_owned());
    let text = if let Some(message) = &app.creation_message {
        format!("{message}\n\n{text}")
    } else {
        text
    };
    render_pane(
        frame,
        preview,
        "Cipher details",
        text,
        app.theme,
        true,
        app.scroll.story,
    );
}

pub(super) fn cipher_preview(app: &App) -> Option<String> {
    match app.cipher_options().get(app.cipher_selected)? {
        CipherOption::Write => None,
        CipherOption::Written(id) => {
            let cipher = app.engine.state().ciphers.get(id)?;
            let recipients = cipher
                .recipients()
                .iter()
                .filter_map(|actor| app.engine.relationship_rules().actor(actor))
                .map(|actor| actor.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!(
                "{}\nDecipher DC: {}\n\nCiphertext: {}\n\nOriginal: {}{}",
                cipher.title,
                cipher.difficulty,
                cipher.ciphertext,
                cipher.plaintext(),
                if recipients.is_empty() {
                    String::new()
                } else {
                    format!("\nTaught to: {recipients}")
                }
            ))
        }
        CipherOption::Discovered(id) => {
            let cipher = app.engine.state().discovered_ciphers.get(id)?;
            let reading = cipher.readable_text().map_or_else(
                || "Press Enter to attempt an Intelligence check.".to_owned(),
                |text| format!("Original: {text}"),
            );
            let foresight = if app.engine.can_use_cipher_foresight(id) {
                foresight_story_hint(app.engine.state(), "this cipher").unwrap_or_default()
            } else {
                String::new()
            };
            Some(format!(
                "{}\nAuthor: {}\n\nCiphertext: {}\n\n{reading}{foresight}",
                cipher.title(),
                cipher.author(),
                cipher.ciphertext()
            ))
        }
        CipherOption::RevealWithSpell(id) => {
            let spell = app.engine.cipher_reveal_spell(id)?;
            let cipher = app.engine.state().discovered_ciphers.get(id)?;
            Some(format!(
                "{}\n\nCast {} to reveal the message. The spell must be available. A leveled cast spends a slot.",
                cipher.title(),
                spell.title
            ))
        }
        CipherOption::Teach { cipher, actor } => {
            let written = app.engine.state().ciphers.get(cipher)?;
            let recipient = app.engine.relationship_rules().actor(actor)?;
            Some(format!("Teach {} to {}.", written.title, recipient.name))
        }
    }
}

pub(super) fn cipher_labels(app: &App) -> Vec<String> {
    app.cipher_options()
        .into_iter()
        .filter_map(|option| match option {
            CipherOption::Write => Some("Write a cipher".to_owned()),
            CipherOption::Written(id) => app
                .engine
                .state()
                .ciphers
                .get(&id)
                .map(|cipher| cipher.title.clone()),
            CipherOption::Discovered(id) => app
                .engine
                .state()
                .discovered_ciphers
                .get(&id)
                .map(|cipher| cipher.title().to_owned()),
            CipherOption::RevealWithSpell(id) => {
                let spell = app.engine.cipher_reveal_spell(&id)?;
                let cipher = app.engine.state().discovered_ciphers.get(&id)?;
                Some(format!("Reveal {} with {}", cipher.title(), spell.title))
            }
            CipherOption::Teach { cipher, actor } => {
                let written = app.engine.state().ciphers.get(&cipher)?;
                let recipient = app.engine.relationship_rules().actor(&actor)?;
                Some(format!("Teach {} to {}", written.title, recipient.name))
            }
        })
        .collect()
}

pub(super) fn render_cipher_actions(app: &App) -> String {
    if let Some(field) = app.cipher_editing {
        let prompt = match field {
            CipherField::Title => "Enter a cipher title.",
            CipherField::Message => "Enter the message to encode.",
        };
        return format!(
            "{prompt}\n\n> {}\n\n[Enter] Continue  [Esc] Cancel",
            app.cipher_input
        );
    }
    let mut lines = Vec::new();
    for (index, label) in cipher_labels(app).iter().enumerate() {
        let marker = if index == app.cipher_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {label}"));
    }
    if let Some(preview) = cipher_preview(app) {
        lines.push(String::new());
        lines.push(preview);
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn render_metamorph_actions(app: &App) -> String {
    if app.metamorph_editing {
        return format!(
            "\nDescribe height, weight, face, voice, hair, or distinguishing marks.\n\n> {}\n\n[Enter] Apply  [Esc] Cancel",
            app.metamorph_input
        );
    }
    let character = app.engine.state().character.as_ref();
    let aquatic = character.is_some_and(|character| character.aquatic_adaptation);
    let appearance = character
        .and_then(|character| character.transformed_appearance.as_deref())
        .unwrap_or("Original");
    let choices = [
        "Describe a new appearance",
        "Restore original appearance",
        if aquatic {
            "Remove aquatic adaptation"
        } else {
            "Adapt to water"
        },
    ];
    let mut lines = vec![
        format!("Appearance: {appearance}"),
        format!(
            "Aquatic adaptation: {}",
            if aquatic { "Active" } else { "Inactive" }
        ),
        String::new(),
    ];
    for (index, choice) in choices.iter().enumerate() {
        let marker = if index == app.metamorph_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {choice}"));
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn render_condition_appearance(app: &App) -> String {
    if app.appearance_editor.editing {
        return format!(
            "\nDescribe the changed appearance.\n\n> {}\n\n[Enter] Apply  [Esc] Cancel",
            app.appearance_editor.input
        );
    }
    let mut lines = Vec::new();
    for (index, (condition, description)) in app.engine.appearance_conditions().iter().enumerate() {
        let marker = if index == app.appearance_editor.selected {
            ">"
        } else {
            " "
        };
        lines.push(format!(
            "{marker} {condition}: {}",
            description.as_deref().unwrap_or("Not described")
        ));
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn render_deferred_recipe_actions(app: &App) -> String {
    let mut lines = vec![String::new()];
    let Some(campaign) = app.campaign.as_ref() else {
        return lines.join("\n");
    };
    for (index, (category, option)) in app.deferred_choices().iter().enumerate() {
        let catalog = &campaign.ruleset.catalog;
        let category_title = catalog
            .creation_categories
            .iter()
            .find(|entry| &entry.id == category)
            .map_or(category.as_str(), |entry| entry.title.as_str());
        let option_title = catalog
            .options
            .iter()
            .find(|entry| &entry.id == option)
            .map_or(option.as_str(), |entry| entry.title.as_str());
        let marker = if index == app.recipe_choice_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {category_title} — {option_title}"));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Select  [Esc] Back".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn render_world_conditions_actions(app: &App) -> String {
    let conditions = app.world_action_removable_conditions();
    let mut lines = vec![String::new()];
    for (index, condition) in conditions.iter().enumerate() {
        let marker = if index == app.world_condition_selected {
            ">"
        } else {
            " "
        };
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
            .map_or_else(
                || condition.to_string(),
                |definition| definition.title.clone(),
            );
        let cost = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
            .map_or("action", |definition| {
                if definition
                    .tags
                    .contains(&storyforge_core::ConditionTag::BonusActionRemovable)
                {
                    "a bonus action"
                } else {
                    "an action"
                }
            });
        lines.push(format!("{marker} Dismiss {title} with {cost}"));
    }
    if conditions.is_empty() {
        lines.push("No dismissible world conditions are active.".to_owned());
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Dismiss  [Esc] Back".to_owned(),
    ]);
    lines.join("\n")
}
