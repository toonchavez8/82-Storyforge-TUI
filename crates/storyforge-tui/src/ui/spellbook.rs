//! Spellbook rendering and presentation.

use super::{App, SpellDefinition, SpellPreparation};

pub(super) fn spellbook_list_text(app: &App) -> String {
    let Some(character) = app.engine.state().character.as_ref() else {
        return "\nCreate a character to see its known spells.".to_owned();
    };
    let entries = app.spellbook_entries();
    if entries.is_empty() {
        return if character.spellcasting.known_spells.is_empty() {
            "\nNo spells are known.".to_owned()
        } else {
            "\nKnown spell IDs have no matching definitions in the active ruleset.".to_owned()
        };
    }

    let prepared_profile = matches!(
        app.spellbook_preparation_policy(),
        Ok(Some(SpellPreparation::Prepared { .. }))
    );
    let mut lines = vec![String::new()];
    for (index, spell) in entries.iter().enumerate() {
        let marker = if index == app.spellbook_selected {
            ">"
        } else {
            " "
        };
        let level = if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {}", spell.level)
        };
        let prepared =
            if prepared_profile && character.spellcasting.prepared_spells.contains(&spell.id) {
                " [prepared]"
            } else {
                ""
            };
        let bonus = if character.spellcasting.bonus_spells.contains(&spell.id) {
            " [bonus]"
        } else {
            ""
        };
        lines.push(format!(
            "{marker} {level}: {}{prepared}{bonus}",
            spell.title
        ));
    }
    if let Some(status) = app.spellbook_flexible_casting_status() {
        lines.push(String::new());
        lines.extend(status.lines().map(str::to_owned));
    }
    lines.join("\n")
}

pub(super) fn spellbook_entry_details(app: &App) -> String {
    let Some(spell) = app.spellbook_entries().get(app.spellbook_selected).copied() else {
        return match app.engine.state().character.as_ref() {
            Some(character) if character.spellcasting.known_spells.is_empty() => {
                "\nNo spell is selected. Known spells from character creation or authorized progression will appear here.".to_owned()
            }
            Some(_) => "\nThe selected spell has no definition in the active ruleset.".to_owned(),
            None => "\nNo character is installed.".to_owned(),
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
    ];
    if app.spellbook_casting_ritual() {
        append_spellbook_cast_preview(app, spell, &mut lines);
    }
    lines.extend([String::new(), spell.description.clone(), String::new()]);
    if app
        .engine
        .state()
        .character
        .as_ref()
        .is_some_and(|character| character.spellcasting.bonus_spells.contains(&spell.id))
    {
        lines.push("Bonus spell: does not count against the class's known-spell limit.".to_owned());
        lines.push(String::new());
    }
    if let Some((resource_id, cast_level)) = app.campaign.as_ref().and_then(|campaign| {
        app.engine.state().character.as_ref().and_then(|character| {
            campaign
                .ruleset
                .catalog
                .available_free_spell_cast(character, &spell.id)
        })
    }) {
        lines.push(format!(
            "Signature Spell: one level {cast_level} free cast ready."
        ));
        if let Some(resource) = app
            .engine
            .state()
            .character
            .as_ref()
            .and_then(|character| character.resources.get(&resource_id))
        {
            lines.push(format!(
                "Free casts remaining: {}/{}",
                resource.current, resource.maximum
            ));
        }
        lines.push(String::new());
    }
    match app.spellbook_preparation_policy() {
        Ok(Some(SpellPreparation::KnownSpells)) => lines.push(
            "Casting policy: spells known. This profile does not prepare spells at rest."
                .to_owned(),
        ),
        Ok(Some(SpellPreparation::Prepared { capacity })) => {
            let prepared = app
                .engine
                .state()
                .character
                .as_ref()
                .map_or(0, |character| character.spellcasting.prepared_spells.len());
            lines.push(format!("Prepared leveled spells: {prepared}/{capacity}"));
            if spell.level == 0 {
                lines.push("Cantrips are always known and cannot be prepared.".to_owned());
            } else {
                lines.push("Press r to change prepared spells during a long rest.".to_owned());
            }
        }
        Ok(None) => lines.push("No class spellcasting profile is configured.".to_owned()),
        Err(reason) => lines.push(format!("Spellcasting profile unavailable: {reason}")),
    }
    if !app.spellbook_casting_ritual() {
        append_spellbook_cast_preview(app, spell, &mut lines);
    }
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn append_effective_spell_level_preview(app: &App, lines: &mut Vec<String>) {
    if let Ok(resolution) = app.spellbook_cast_preview()
        && resolution.automatic_spell_level_increase > 0
    {
        lines.push(format!(
            "Effective spell level: {} (feature bonus +{})",
            resolution.effective_spell_level(),
            resolution.automatic_spell_level_increase,
        ));
    }
}

pub(super) fn append_spellbook_cast_preview(
    app: &App,
    spell: &SpellDefinition,
    lines: &mut Vec<String>,
) {
    if !app.spellbook_casting() {
        return;
    }
    lines.push(String::new());
    let slot = if app.spellbook_casting_ritual() {
        "ritual (no spell slot)".to_owned()
    } else if app.spellbook_cast_free_resource.is_some() {
        app.spellbook_cast_slot.map_or_else(
            || "free cast".to_owned(),
            |level| format!("Signature free cast at level {level}"),
        )
    } else {
        app.spellbook_cast_slot.map_or_else(
            || "Cantrip".to_owned(),
            |level| format!("Level {level} slot"),
        )
    };
    let targeting = if let Some(feet) = app.spellbook_cast_area_center_feet_from_player {
        format!("around a point {feet} feet from you")
    } else if app.spellbook_cast_targets_actor() {
        format!("at {}", app.spellbook_cast_target_name())
    } else {
        "as a story effect".to_owned()
    };
    lines.push(format!(
        "Cast preview: {} {targeting} using {slot}",
        spell.title
    ));
    append_effective_spell_level_preview(app, lines);
    if app.spellbook_casting_ritual() {
        lines.push(
            "Ritual casting adds one minute; the spell uses its base level with no slot or upcast."
                .to_owned(),
        );
    } else if matches!(
        spell.casting.time,
        storyforge_core::SpellCastingTime::BonusAction { .. }
    ) {
        lines.push("Casting time: Bonus action".to_owned());
    }
    append_spellbook_target_preview(app, lines);
    if app.spellbook_can_cycle_area_center() {
        lines.push(
            if let Some(feet) = app.spellbook_cast_area_center_feet_from_player {
                format!("Area center: {feet} feet from you. Press o to change it.")
            } else {
                "Press o to choose an area center.".to_owned()
            },
        );
    }
    if !app.spellbook_casting_ritual() {
        if let Some(summary) = app.spellbook_cast_metamagic_summary() {
            lines.push(summary);
        } else {
            lines.push("Press g to choose up to two learned Metamagic options.".to_owned());
        }
        if let Some(summary) = app.spellbook_cast_fierce_spell_summary() {
            lines.push(summary);
        } else if app.spellbook_cast_fierce_spell_available() {
            lines.push("Press h to cycle Fierce Spell's level increase.".to_owned());
        }
        if let Some(summary) = app.spellbook_cast_resistant_spell_summary() {
            lines.push(summary);
        } else if app.spellbook_cast_resistant_spell_available() {
            lines.push("Press r to add defensive spell levels with Resistant Spell.".to_owned());
        }
    }
    if let Some(summary) = app.spellbook_condition_cure_summary() {
        lines.push(summary);
    }
    if let Some(cost) = app.spellbook_cast_sorcery_point_cost() {
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        lines.push(format!("Total Sorcery Point cost: {cost} {unit}"));
    }
    if let Some(preview) = app.spellbook_cast_preview_text() {
        if preview.is_empty() {
            lines.push("No target effects are configured.".to_owned());
        } else {
            lines.extend(preview.lines().map(str::to_owned));
        }
    }
    if let Some(choices) = app.spellbook_metamagic_selection_text() {
        lines.push(String::new());
        lines.extend(choices.lines().map(str::to_owned));
    } else {
        lines.push("Enter casts; Esc returns to the spell list.".to_owned());
    }
}

fn append_spellbook_target_preview(app: &App, lines: &mut Vec<String>) {
    if app.spellbook_can_cycle_cast_target() {
        lines.push("Tab switches target.".to_owned());
    }
    if !app.spellbook_can_select_multiple_targets() {
        return;
    }
    let selected = app
        .spellbook_selected_cast_targets()
        .iter()
        .map(|target| app.spellbook_target_name(*target))
        .collect::<Vec<_>>()
        .join(", ");
    lines.push(format!(
        "Targets {}/{}: {selected}.",
        app.spellbook_selected_cast_targets().len(),
        app.spellbook_cast_target_limit()
    ));
    lines.push("Space adds or removes the highlighted target.".to_owned());
}
