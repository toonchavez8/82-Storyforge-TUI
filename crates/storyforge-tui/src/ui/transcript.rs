//! Transcript rendering and presentation.

use super::{
    AbilityScores, App, CreationStepKind, LevelUpMode, LongRestMode, Screen, ShortRestMode,
    active_condition_labels, append_combat_condition_status, append_combat_separation_status,
    cipher_labels, companion_action_lines, companion_planner_details, derive_character_in_state,
    dynamic_field_lines, hostile_spell_reaction_choices, hostile_spell_reaction_title,
    hunted_tracking_text, id, inspiration_summary, inventory_list_text, journal_text,
    known_rumor_lines, level_up_details_text, magic_sense_text, planner_text,
    protection_reaction_choices, regional_details, render_cipher_actions,
    render_combat_action_label, render_combat_battle, render_condition_appearance,
    render_crafting_actions, render_crafting_preview, render_creation_story,
    render_deferred_recipe_actions, render_exam_actions, render_exam_details, render_map_actions,
    render_metamorph_actions, render_puzzle_actions, render_puzzle_details, render_school_actions,
    render_school_details, render_wait_actions, render_wait_details,
    render_world_conditions_actions, render_world_map, resource_actions, resource_details,
    secret_journal_text, shop_list_text, spellbook_list_text, visual_observation_text,
};

/// Produces unwrapped text and choices for the line-oriented interface.
pub(crate) fn transcript_view(app: &App) -> crate::transcript::View {
    let mut view = transcript_view_inner(app);
    if let Some(alignment) = app.engine.headmaster_alignment() {
        view.body = format!("Headmaster control · {alignment}\n{}", view.body);
        view.key = format!("headmaster:{alignment}:{}", view.key);
    }
    view
}

#[expect(
    clippy::too_many_lines,
    reason = "the screen dispatch keeps transcript coverage visible in one place"
)]
pub(super) fn transcript_view_inner(app: &App) -> crate::transcript::View {
    use crate::transcript::View;

    if let Some(message) = &app.recovery_message {
        return View {
            key: "save-recovery".into(),
            heading: "Save recovery".into(),
            body: message.clone(),
            actions: vec!["Quit and restore the matching pack".into()],
        };
    }
    if let Some(notice) = &app.content_notice {
        return View {
            key: "content-notice".into(),
            heading: "Campaign content notice".into(),
            body: notice.join("\n"),
            actions: vec!["Acknowledge and continue".into()],
        };
    }
    if let Some(pending) = &app.pending_inspiration {
        let mut actions = vec!["Accept the roll".into()];
        actions.extend(
            pending
                .roll
                .dice
                .iter()
                .enumerate()
                .map(|(index, die)| format!("Reroll die {} ({})", index + 1, die.value)),
        );
        actions.push("Cancel".into());
        return View {
            key: "heroic-inspiration".into(),
            heading: "Heroic Inspiration".into(),
            body: inspiration_summary(pending),
            actions,
        };
    }
    if let Some(pending) = &app.pending_weapon_damage_rerolls {
        return View {
            key: "weapon-damage-rerolls".into(),
            heading: "Great Weapon Fighting".into(),
            body: pending.text(),
            actions: pending.actions(),
        };
    }
    if app.character_open
        && let Some(character) = app.engine.state().character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        let state = app.engine.state();
        let body = derive_character_in_state(character, &campaign.ruleset.catalog, state)
            .map_or_else(
                |error| format!("Unable to derive character: {error}"),
                |derived| {
                    let mut lines = vec![format!("Exhaustion {}", derived.exhaustion_levels)];
                    if let Some(armor_class) = derived.values.get(&id("core.derived.armor_class")) {
                        lines.push(format!("Armor Class: {armor_class}"));
                    }
                    if let Some(alignment) = &derived.lunar_alignment {
                        lines.push(format!("Alignment: {alignment}"));
                    }
                    lines.extend(active_condition_labels(state, &campaign.ruleset.catalog));
                    for section in &campaign.ruleset.sheet.sections {
                        for field in &section.fields {
                            lines.extend(dynamic_field_lines(
                                field,
                                character,
                                &derived,
                                &campaign.ruleset.catalog,
                                state,
                            ));
                        }
                    }
                    lines.join("\n")
                },
            );
        return View {
            key: format!("character:{body}"),
            heading: format!("Character · {}", character.identity.name),
            body,
            actions: Vec::new(),
        };
    }
    match app.screen {
        Screen::Creation => {
            let key = format!(
                "creation:{:?}:{}",
                app.creation.stage, app.creation.configured_step
            );
            let actions = if app.creation_step_is(CreationStepKind::Identity)
                || app.creation_step_is(CreationStepKind::Review)
            {
                vec!["Confirm".into()]
            } else if app.creation_step_is(CreationStepKind::AbilityScores) {
                transcript_ability_choices(app)
            } else {
                app.creation_options()
                    .iter()
                    .map(|option| format!("{} — {}", option.title, option.description))
                    .collect()
            };
            View {
                key,
                heading: "Character creation".into(),
                body: render_creation_story(app),
                actions,
            }
        }
        Screen::Story => {
            if let Some(combat) = &app.engine.state().combat {
                if let Some(pending) = &combat.pending_additional_opponent_foresight {
                    let name = combat
                        .setup
                        .additional_opponents
                        .iter()
                        .find(|opponent| opponent.id == pending.attacker)
                        .map_or_else(
                            || format!("opponent {}", pending.attacker.0),
                            |opponent| opponent.name.clone(),
                        );
                    let actions =
                        std::iter::once("Roll normally".to_owned())
                            .chain(app.engine.state().foresight_rolls.iter().enumerate().map(
                                |(index, value)| format!("Use Foresight {} ({value})", index + 1),
                            ))
                            .collect();
                    return View {
                        key: format!("additional-opponent-foresight:{}", combat.round),
                        heading: "Foresight choice".into(),
                        body: format!("{name} is about to attack."),
                        actions,
                    };
                }
                if let Some(pending) = &combat.pending_protection_attack {
                    return View {
                        key: format!("protection-reaction:{}", combat.round),
                        heading: "Protection reaction".into(),
                        body: format!(
                            "{} attacks an ally. Protection can impose disadvantage.",
                            combat.setup.enemy_name
                        ),
                        actions: protection_reaction_choices(combat, pending),
                    };
                }
                if let Some(pending) = combat.pending_enemy_spell.as_deref() {
                    let title = hostile_spell_reaction_title(app, combat, pending);
                    return View {
                        key: format!("hostile-spell:{}:{title}", combat.round),
                        heading: "Spell reaction".into(),
                        body: title,
                        actions: hostile_spell_reaction_choices(app, combat),
                    };
                }
                let actions = if combat.pending_enemy_attack.is_some()
                    || combat.pending_protection_attack.is_some()
                    || combat.pending_condition_resistance.is_some()
                    || !combat.pending_hazard_resistances.is_empty()
                {
                    Vec::new()
                } else {
                    app.combat_actions()
                        .iter()
                        .map(|action| render_combat_action_label(app, combat, *action))
                        .collect()
                };
                let mut status = Vec::new();
                append_combat_separation_status(&mut status, combat);
                append_combat_condition_status(&mut status, app, combat);
                let status = status.join("\n");
                return View {
                    key: format!("combat:{}:{status}", combat.round),
                    heading: format!("Duel, round {}", combat.round),
                    body: format!("{}\n{}", render_combat_battle(app, combat, 100), status),
                    actions,
                };
            }
            let scene = app.active_scene();
            let mut body = scene.map_or_else(String::new, |scene| app.visible_scene_text(scene));
            if let Some(tracking) = &app.engine.state().hunted_tracking {
                body.push_str("\n\n");
                body.push_str(&hunted_tracking_text(tracking));
            }
            if let Some(sense) = &app.engine.state().magic_sense {
                body.push_str("\n\n");
                body.push_str(&magic_sense_text(sense));
            }
            if let Some(observation) = &app.engine.state().visual_observation {
                body.push_str("\n\n");
                body.push_str(&visual_observation_text(observation));
            }
            View {
                key: scene.map_or_else(
                    || "story:empty".into(),
                    |scene| format!("story:{}", scene.id),
                ),
                heading: scene.map_or_else(|| "Story".into(), |scene| scene.title.clone()),
                body,
                actions: app
                    .visible_choices()
                    .iter()
                    .map(|choice| choice.label.clone())
                    .collect(),
            }
        }
        Screen::Map => {
            let body = format!("{}\n{}", render_world_map(app), render_map_actions(app));
            View {
                key: format!("map:{body}"),
                heading: "World map".into(),
                body,
                actions: if app
                    .engine
                    .state()
                    .world
                    .as_ref()
                    .is_some_and(|world| world.journey.is_none())
                {
                    app.available_routes()
                        .iter()
                        .map(|route| app.location_title(&route.to))
                        .collect()
                } else {
                    Vec::new()
                },
            }
        }
        Screen::Relationships => {
            let options = app.relationship_options();
            let mut lines = known_rumor_lines(app);
            if let Some((id, _, _)) = options.get(app.relationship_selected)
                && let Some(actor) = app.engine.relationship_rules().actor(id)
            {
                let band = app
                    .engine
                    .relationship_rules()
                    .attitude(app.engine.state(), id);
                lines.push(format!("{} · {band:?}", actor.name));
            }
            View {
                key: format!("relationships:{lines:?}"),
                heading: "Relationships".into(),
                body: lines.join("\n"),
                actions: options.into_iter().map(|(_, label, _)| label).collect(),
            }
        }
        Screen::Investigations => {
            let body = secret_journal_text(app);
            View {
                key: format!("investigations:{body}"),
                heading: "Investigations".into(),
                body,
                actions: app
                    .investigation_sources()
                    .into_iter()
                    .map(|source| source.label.clone())
                    .collect(),
            }
        }
        Screen::Regions => {
            let body = regional_details(app);
            View {
                key: format!("regions:{body}"),
                heading: "Regional control".into(),
                body,
                actions: app
                    .regional_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Companions => {
            let name = app
                .visible_companions()
                .get(app.companion_selected)
                .map(|definition| {
                    app.engine
                        .relationship_rules()
                        .actor(&definition.actor)
                        .map_or(definition.actor.as_str(), |actor| actor.name.as_str())
                });
            View {
                key: format!("companions:{:?}:{:?}", name, app.companion_action_selected),
                heading: "Companions".into(),
                body: name.map_or_else(
                    || "No companions are known here.".into(),
                    |name| companion_action_lines(app, name, app.visible_companions().len()),
                ),
                actions: app
                    .companion_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::CompanionPlanner => {
            let body = companion_planner_details(app);
            View {
                key: format!("companion-planner:{body}"),
                heading: "Companion planner".into(),
                body,
                actions: app
                    .companion_world_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Campaign => {
            let body = transcript_campaign_progress(app);
            View {
                key: format!("campaign:{body}"),
                heading: "Campaign progress".into(),
                body,
                actions: app
                    .campaign_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Ciphers => {
            let body = render_cipher_actions(app);
            crate::transcript::View {
                key: format!("ciphers:{body}"),
                heading: "Ciphers".into(),
                body,
                actions: if app.cipher_editing.is_some() {
                    Vec::new()
                } else {
                    cipher_labels(app)
                },
            }
        }
        Screen::LevelUp => transcript_level_up(app),
        Screen::LongRest => {
            let draft = &app.long_rest;
            let heading = match draft.as_ref().map(|draft| draft.mode) {
                Some(LongRestMode::PreviousCantrip) => "Cantrip to replace",
                Some(LongRestMode::ReplacementCantrip) => "New cantrip",
                Some(LongRestMode::PreviousMastery) => "Mastery to replace",
                Some(LongRestMode::ReplacementMastery) => "New mastery",
                _ => "Long rest",
            };
            View {
                key: format!("long-rest:{draft:?}"),
                heading: heading.into(),
                body: "Select a numbered action. Use :keys r to finish or :back to cancel.".into(),
                actions: app.long_rest_transcript_actions(),
            }
        }
        Screen::ShortRest => {
            let mut actions = Vec::new();
            if let Some(draft) = &app.short_rest
                && draft.mode != ShortRestMode::Rest
            {
                return View {
                    key: format!("short-rest:{draft:?}"),
                    heading: "Memorize Spell".into(),
                    body: "Select a spell to exchange. Press Esc to return.".into(),
                    actions: app
                        .short_rest_exchange_spells()
                        .iter()
                        .map(|s| s.title.clone())
                        .collect(),
                };
            }
            for dice in app.engine.short_rest_hit_dice_choices() {
                actions.push(format!("Roll a d{} Hit Die", dice.sides));
            }
            if let Some(slots) = app.engine.short_rest_slot_recovery_options() {
                actions.extend(
                    slots
                        .available
                        .keys()
                        .map(|level| format!("Add a level {level} slot")),
                );
            }
            if !app.engine.short_rest_spell_exchanges().is_empty() {
                actions.push("Memorize Spell".into());
            }
            View {
                key: format!("short-rest:{:?}", app.short_rest),
                heading: "Short Rest".into(),
                body: format!(
                    "Roll Hit Dice, select slots, or Memorize Spell. Use :keys R to finish the rest.\nHit Dice rolled: {}",
                    app.engine.state().short_rest_hit_dice_spent.unwrap_or(0)
                ),
                actions,
            }
        }
        _ => {
            let body = match app.screen {
                Screen::Map => render_world_map(app),
                Screen::Journal => {
                    let tabs = app.available_journal_tabs().into_iter().map(|tab| {
                        if tab == app.journal_tab {
                            format!("[{}]", tab.title())
                        } else {
                            tab.title().to_owned()
                        }
                    }).collect::<Vec<_>>().join(" ");
                    format!("{tabs}\n\n{}", journal_text(app))
                }
                Screen::School => format!("{}\n{}", render_school_details(app), render_school_actions(app)),
                Screen::Planner => planner_text(app),
                Screen::Resources => format!("{}\n{}", resource_details(app), resource_actions(app)),
                Screen::Puzzles => format!("{}\n{}", render_puzzle_details(app), render_puzzle_actions(app)),
                Screen::Exams => format!("{}\n{}", render_exam_details(app), render_exam_actions(app)),
                Screen::Wait => format!("{}\n{}", render_wait_details(app), render_wait_actions(app)),
                Screen::Crafting => format!("{}\n{}", render_crafting_preview(app), render_crafting_actions(app)),
                Screen::Inventory => inventory_list_text(app, &app.inventory_entries()),
                Screen::Shop => shop_list_text(app),
                Screen::Spellbook => spellbook_list_text(app),
                Screen::Ciphers => render_cipher_actions(app),
                Screen::MetamorphMagic => render_metamorph_actions(app),
                Screen::ConditionAppearance => render_condition_appearance(app),
                Screen::RecipeChoices => render_deferred_recipe_actions(app),
                Screen::WorldConditions => render_world_conditions_actions(app),
                Screen::Help => "Use :keys followed by key names or letters. Examples include :keys c and :keys Esc.".into(),
                _ => "Use :keys Up, :keys Down, :confirm, or :back to navigate this screen.".into(),
            };
            View {
                key: format!("{:?}:{body}", app.screen),
                heading: format!("{:?}", app.screen),
                body,
                actions: Vec::new(),
            }
        }
    }
}

pub(super) fn transcript_ability_choices(app: &App) -> Vec<String> {
    if app.creation.draft.ability_generation.is_none() {
        return vec!["Digital Roll".into(), "Point Buy".into()];
    }
    if app.creation.draft.ability_scores.is_some() {
        let mut actions = vec!["Accept these scores".into()];
        if app.next_ability_method().is_some() {
            actions.push("Switch ability method".into());
        }
        return actions;
    }
    let mut actions = AbilityScores::abilities()
        .iter()
        .enumerate()
        .map(|(index, ability)| {
            if app.creation.draft.ability_generation
                == Some(storyforge_core::AbilityGenerationMethod::DigitalRoll)
            {
                let score = app.creation.assigned_rolls[index]
                    .and_then(|roll| app.creation.ability_rolls.get(roll))
                    .map_or_else(|| "unassigned".to_owned(), ToString::to_string);
                format!(
                    "Assign {ability:?}: {score}. Pool {:?}, selected {} (use :keys Left or Right)",
                    app.creation.ability_rolls,
                    app.ability_pool_selected + 1
                )
            } else {
                format!(
                    "{ability:?}: {} (use :keys Left or Right to adjust)",
                    app.creation.point_buy_scores.get(*ability)
                )
            }
        })
        .collect::<Vec<_>>();
    actions.push("Confirm ability scores".into());
    if app.next_ability_method().is_some() {
        actions.push("Switch ability method".into());
    }
    actions
}

pub(super) fn transcript_campaign_progress(app: &App) -> String {
    let Some(progress) = &app.engine.state().campaign else {
        return "This campaign has no arc rules.".into();
    };
    let mut lines = vec![
        format!("Arc: {}", progress.active_arc),
        format!("World phase: {}", progress.world_phase),
    ];
    for (pressure, value) in &progress.pressures {
        lines.push(format!("{pressure}: {value}"));
    }
    for decision in &progress.decisions {
        lines.push(format!("Decision: {}", decision.summary));
    }
    if let Some(preview) = &progress.pending {
        lines.push(format!("Next arc: {}", preview.destination));
        lines.extend(
            preview
                .blockers
                .iter()
                .map(|blocker| format!("Blocked: {blocker}")),
        );
        lines.extend(preview.packs.iter().map(|pack| format!("Unlock: {pack}")));
    }
    if let Some(ending) = &progress.ending {
        lines.push(ending.world.text.clone());
    }
    lines.join("\n")
}

pub(super) fn transcript_level_up(app: &App) -> crate::transcript::View {
    use crate::transcript::View;

    let Some(workflow) = &app.level_up else {
        return View {
            key: "level:unavailable".into(),
            heading: "Level up".into(),
            body: app
                .level_up_message
                .as_deref()
                .unwrap_or("No level-up draft.")
                .to_owned(),
            actions: Vec::new(),
        };
    };
    let actions = match workflow.mode {
        LevelUpMode::Class => workflow
            .class_options
            .iter()
            .map(|id| app.level_up_class_title(id))
            .collect(),
        LevelUpMode::Review => vec!["Confirm level-up".into()],
        LevelUpMode::Metamagic => app
            .level_up_metamagic_candidates()
            .iter()
            .map(|option| option.title.clone())
            .collect(),
        LevelUpMode::FeatureChoices(_) => app
            .level_up_feature_choice_candidates()
            .iter()
            .map(|option| option.title.clone())
            .collect(),
        _ => app
            .level_up_candidates()
            .iter()
            .map(|spell| format!("Level {}: {}", spell.level, spell.title))
            .collect(),
    };
    View {
        key: format!("level:{:?}:{}", workflow.mode, workflow.next_level),
        heading: format!("Level up to {}", workflow.next_level),
        body: level_up_details_text(app),
        actions,
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;

    #[test]
    fn transcript_shows_level_up_rejection_reason_without_a_draft() {
        let mut app = App::default();
        app.level_up_message = Some("The character needs more experience.".to_owned());

        let view = super::transcript_level_up(&app);

        assert_eq!(view.body, "The character needs more experience.");
    }
}
