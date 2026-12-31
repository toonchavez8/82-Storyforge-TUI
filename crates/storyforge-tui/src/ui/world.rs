//! World rendering and presentation.

use super::{
    App, Constraint, Frame, Layout, Rect, Screen, crafting_item_title, foresight_story_hint,
    inspiration_text, planner_text, render_actions_panel, render_cipher_screen,
    render_inventory_screen, render_journal_screen, render_level_up_screen,
    render_long_rest_screen, render_pane, render_shop_screen, render_short_rest_screen,
    render_spellbook_screen, render_story_panel,
};

pub(super) fn render_focused_screen(frame: &mut Frame, area: Rect, app: &App) -> bool {
    match app.screen {
        Screen::Campaign => render_campaign_screen(frame, area, app),
        Screen::Investigations => render_investigations_screen(frame, area, app),
        Screen::Companions => render_companions_screen(frame, area, app),
        Screen::Factions => render_factions_screen(frame, area, app),
        Screen::Regions => render_regions_screen(frame, area, app),
        Screen::CompanionPlanner => render_companion_planner(frame, area, app),
        Screen::Relationships => render_relationships_screen(frame, area, app),
        Screen::Planner => render_planner_screen(frame, area, app),
        Screen::Cohorts => render_cohorts_screen(frame, area, app),
        Screen::School | Screen::Resources | Screen::Wait | Screen::Puzzles | Screen::Exams => {
            render_time_action_screen(frame, area, app);
        }
        Screen::LongRest => render_long_rest_screen(frame, area, app),
        Screen::ShortRest => render_short_rest_screen(frame, area, app),
        Screen::Journal => render_journal_screen(frame, area, app),
        Screen::Ciphers => render_cipher_screen(frame, area, app),
        Screen::Shop => render_shop_screen(frame, area, app),
        Screen::Inventory => render_inventory_screen(frame, area, app),
        Screen::Spellbook => render_spellbook_screen(frame, area, app),
        Screen::LevelUp => render_level_up_screen(frame, area, app),
        _ => return false,
    }
    true
}

pub(super) fn render_time_action_screen(frame: &mut Frame, area: Rect, app: &App) {
    if app.screen == Screen::Exams
        && let Some(pending) = &app.pending_inspiration
    {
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
    let action_height = match app.screen {
        Screen::Wait => 10,
        _ => 8,
    };
    let [details, actions] =
        Layout::vertical([Constraint::Min(8), Constraint::Length(action_height)]).areas(area);
    render_story_panel(frame, details, app);
    render_actions_panel(frame, actions, app);
}

pub(super) fn render_planner_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "World planner",
        planner_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

pub(super) fn render_cohorts_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "Cohort standings",
        cohort_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

pub(super) fn render_relationships_screen(frame: &mut Frame, area: Rect, app: &App) {
    use storyforge_core::RelationshipAxis;
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.relationship_options();
    let mut lines = Vec::new();
    let start = app.relationship_selected.saturating_sub(3);
    for (index, (_, label, _)) in options.iter().enumerate().skip(start).take(4) {
        lines.push(format!(
            "{} {label}",
            if index == app.relationship_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if lines.is_empty() {
        lines.push("No conversations are available here.".into());
    }
    lines.push("↑/↓ select  Enter confirm  j/k scroll  Esc return".into());
    render_pane(
        frame,
        actions,
        "Relationships",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );

    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some((id, _, command)) = options.get(app.relationship_selected) {
        let rules = app.engine.relationship_rules();
        if let Some(actor) = rules.actor(id) {
            let axes = rules
                .relationship(app.engine.state(), id)
                .unwrap_or_default();
            let band = rules.attitude(app.engine.state(), id);
            let attitude = band.map_or_else(|| "Unknown".to_owned(), |band| format!("{band:?}"));
            text.push(format!("{} ({}) · {attitude}", actor.name, actor.pronouns));
            if let Some(minutes) = rules.veela_charm_minutes_remaining(app.engine.state(), id) {
                text.push(format!("Friendly while charmed · {minutes} minutes remain"));
            } else if rules.actor_knows_veela_charm(app.engine.state(), id) {
                text.push("Remembers being charmed.".into());
            }
            for axis in [
                RelationshipAxis::Trust,
                RelationshipAxis::Respect,
                RelationshipAxis::Fear,
                RelationshipAxis::Affection,
                RelationshipAxis::Rivalry,
                RelationshipAxis::Obligation,
            ] {
                text.push(format!(
                    "{axis:?} {:+}",
                    axes.get(&axis).copied().unwrap_or_default()
                ));
            }
            if let Some(entry) = app.engine.state().relationships.actors.get(id) {
                for memory in entry.memories.iter().rev() {
                    text.push(format!(
                        "{}{}",
                        memory.summary,
                        if memory.discussed { " (discussed)" } else { "" }
                    ));
                }
            }
            if !matches!(
                command,
                storyforge_core::RelationshipCommand::ListenRumor { .. }
                    | storyforge_core::RelationshipCommand::DisproveRumor { .. }
                    | storyforge_core::RelationshipCommand::UseVeelaCharm { .. }
            ) && let Err(reason) =
                rules.plan_with_inventory(app.engine.state(), command, app.engine.inventory_rules())
            {
                text.push(reason);
            }
        }
    }
    text.extend(known_rumor_lines(app));
    render_pane(
        frame,
        details,
        "NPC details",
        text.join("\n"),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn known_rumor_lines(app: &App) -> Vec<String> {
    let Some(campaign) = &app.campaign else {
        return Vec::new();
    };
    app.engine
        .state()
        .living_world
        .rumors
        .player_known
        .values()
        .filter_map(|knowledge| {
            let text = campaign
                .living_world
                .rumors
                .text(&knowledge.rumor, &knowledge.variant)?;
            Some(format!("Report ({:?}) · {text}", knowledge.confidence))
        })
        .collect()
}

pub(super) fn companion_planner_details(app: &App) -> String {
    let state = app.engine.state();
    let catalog = app.engine.social_rules().companion_world.catalog();
    let mut lines = Vec::new();
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    for goal in &catalog.goals {
        if let Some(progress) = state.companion_world.goals.get(&goal.id) {
            lines.push(format!("{} · {:?}", goal.title, progress.status));
            if let Some(stage) = goal.stages.get(progress.stage) {
                lines.push(format!(
                    "  {} ({}/{})",
                    stage.text, progress.progress, stage.required
                ));
                if let Some(day) = stage.deadline_day {
                    lines.push(format!("  Deadline at day {}", day.saturating_add(1)));
                }
            }
        }
    }
    for assignment in state.companion_world.assignments.values() {
        let activity = catalog
            .activities
            .iter()
            .find(|entry| entry.id == assignment.activity)
            .map_or_else(
                || assignment.activity.to_string(),
                |entry| entry.title.clone(),
            );
        let time = storyforge_core::WorldClock {
            total_minutes: assignment.return_at.unwrap_or(assignment.ends),
        }
        .display();
        lines.push(format!(
            "{activity} · {:?} · return {time}",
            assignment.status
        ));
        if let Some(summary) = state.companion_world.summaries.get(&assignment.id) {
            let result = if summary.success {
                "Succeeded"
            } else if assignment.interrupted {
                "Recalled"
            } else {
                "Failed"
            };
            let roll = summary
                .roll
                .map_or_else(String::new, |roll| format!(" · d20 {roll}"));
            lines.push(format!(
                "  {result}{roll}{}",
                if summary.acknowledged { " · read" } else { "" }
            ));
        }
    }
    if lines.is_empty() {
        lines.push("Start a goal or reserve a companion to plan downtime.".into());
    }
    lines.join("\n")
}

pub(super) fn render_companion_planner(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.companion_world_options();
    let mut lines: Vec<_> = options
        .iter()
        .enumerate()
        .skip(app.companion_world_selected.saturating_sub(3))
        .take(4)
        .map(|(index, (label, _))| {
            format!(
                "{} {label}",
                if index == app.companion_world_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("No companion actions are available.".into());
    }
    lines.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Companion plans",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Goals and returns",
        companion_planner_details(app),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn regional_details(app: &App) -> String {
    let social = app.engine.social_rules();
    let state = app.engine.state();
    let mut lines = Vec::new();
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    for region in &social.regions.catalog().regions {
        let control = match social.regions.control(state, &region.id) {
            Some(storyforge_core::RegionControl::Controlled(faction)) => social
                .factions
                .factions()
                .find(|entry| entry.id == faction)
                .map_or_else(|| faction.to_string(), |entry| entry.name.clone()),
            Some(storyforge_core::RegionControl::Contested) => "Contested".into(),
            _ => "Uncontrolled".into(),
        };
        lines.push(format!("{} · {control}", region.name));
        let influence = state
            .regions
            .influence
            .get(&region.id)
            .unwrap_or(&region.initial_influence);
        for (faction, value) in influence {
            let name = social
                .factions
                .factions()
                .find(|entry| &entry.id == faction)
                .map_or_else(|| faction.to_string(), |entry| entry.name.clone());
            lines.push(format!("  {name} · {value}"));
        }
        for effect in social.regions.active_effects(state, &region.id) {
            lines.push(format!("  {}", effect.description));
        }
    }
    if lines.is_empty() {
        lines.push("No regions are configured.".into());
    }
    lines.join("\n")
}

pub(super) fn render_regions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.regional_options();
    let mut lines: Vec<_> = options
        .iter()
        .enumerate()
        .skip(app.region_selected.saturating_sub(3))
        .take(4)
        .map(|(index, (label, _))| {
            format!(
                "{} {label}",
                if index == app.region_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("No regional actions are available here.".into());
    }
    lines.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Regional actions",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Regional control",
        regional_details(app),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn render_factions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let Some(faction) = app.selected_faction() else {
        render_pane(
            frame,
            area,
            "Factions",
            "No factions are configured.",
            app.theme,
            true,
            0,
        );
        return;
    };
    let options = app.faction_actions();
    let mut lines = vec![faction.name.clone()];
    for (index, action) in options
        .iter()
        .enumerate()
        .skip(app.faction_action_selected.saturating_sub(2))
        .take(3)
    {
        lines.push(format!(
            "{} {}{}",
            if index == app.faction_action_selected {
                ">"
            } else {
                " "
            },
            action.label,
            if app
                .engine
                .state()
                .factions
                .completed_actions
                .contains(&action.id)
            {
                " (completed)"
            } else {
                ""
            }
        ));
    }
    if options.is_empty() {
        lines.push("No actions available in this scene.".into());
    }
    lines.push("←/→ faction  ↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Factions",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Reputation history",
        faction_details(app, faction),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn faction_details(app: &App, faction: &storyforge_core::FactionDefinition) -> String {
    let rules = &app.engine.social_rules().factions;
    let state = app.engine.state();
    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(rank) = rules.rank(state, &faction.id) {
        let reputation = storyforge_core::FactionRules::reputation(state, &faction.id);
        let filled = usize::try_from((reputation + 100) / 10)
            .unwrap_or(0)
            .min(20);
        text.push(format!("{} · Reputation {reputation:+}", rank.name));
        text.push(format!(
            "[{}{}]",
            "#".repeat(filled),
            "-".repeat(20 - filled)
        ));
    }
    if let Some(leader) = rules.leader(state, &faction.id) {
        let name = faction
            .groups
            .iter()
            .find(|group| &group.id == leader)
            .map_or(leader.as_str(), |group| group.name.as_str());
        text.push(format!("Leadership · {name}"));
    }
    for goal in &faction.known_goals {
        text.push(format!("Known goal · {goal}"));
    }
    for group in &faction.groups {
        text.push(format!("Subgroup · {}", group.name));
    }
    for (label, related) in [("Ally", &faction.allies), ("Rival", &faction.rivals)] {
        for id in related {
            let name = rules
                .factions()
                .find(|entry| &entry.id == id)
                .map_or(id.as_str(), |entry| entry.name.as_str());
            text.push(format!("{label} · {name}"));
        }
    }
    for (quest, progress) in app
        .tracked_quests()
        .filter(|(quest, _)| faction.quests.contains(&quest.id))
    {
        text.push(format!("Quest · {} · {:?}", quest.title, progress.state));
    }
    for entry in state
        .factions
        .ledger
        .iter()
        .rev()
        .filter(|entry| entry.faction == faction.id)
    {
        let reason = rules
            .actions()
            .find(|action| action.id == entry.reason)
            .map_or(entry.reason.as_str(), |action| action.label.as_str());
        text.push(format!("{:+} · {reason}", entry.change.applied));
    }
    text.join("\n")
}

pub(super) fn secret_journal_text(app: &App) -> String {
    let rules = &app.engine.social_rules().secrets;
    let entries: Vec<_> = app
        .engine
        .state()
        .secrets
        .entries
        .iter()
        .map(|entry| {
            let title = rules
                .definition(&entry.secret)
                .map_or(entry.secret.as_str(), |secret| secret.title.as_str());
            let actor = app
                .engine
                .relationship_rules()
                .actor(&entry.actor)
                .map_or(entry.actor.as_str(), |actor| actor.name.as_str());
            format!(
                "{title} · {:?}\n{actor} · {:?}\n{}",
                entry.confidence, entry.knowledge, entry.testimony
            )
        })
        .collect();
    if entries.is_empty() {
        "No testimony recorded yet.".into()
    } else {
        entries.join("\n\n")
    }
}

pub(super) fn render_investigations_screen(frame: &mut Frame, area: Rect, app: &App) {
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
    let [actions, details] =
        Layout::vertical([Constraint::Length(10), Constraint::Min(3)]).areas(area);
    let sources = app.investigation_sources();
    let mut lines = Vec::new();
    for (index, source) in sources
        .iter()
        .enumerate()
        .skip(app.secret_selected.saturating_sub(3))
        .take(4)
    {
        lines.push(format!(
            "{} {}",
            if index == app.secret_selected {
                ">"
            } else {
                " "
            },
            source.label
        ));
    }
    if lines.is_empty() {
        lines.push("No investigations available here.".into());
    }
    lines.push("↑/↓ select  Enter investigate  Esc return".into());
    if sources
        .get(app.secret_selected)
        .is_some_and(|source| app.engine.can_use_investigation_foresight(&source.id))
        && let Some(hint) = foresight_story_hint(app.engine.state(), "this investigation")
    {
        lines.push(hint.trim().to_owned());
    }
    render_pane(
        frame,
        actions,
        "Investigations",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    let mut details_text = secret_journal_text(app);
    if let Some(message) = &app.creation_message {
        details_text = format!("{message}\n\n{details_text}");
    }
    render_pane(
        frame,
        details,
        "Recorded testimony",
        details_text,
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn render_campaign_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(9), Constraint::Min(3)]).areas(area);
    let options = app.campaign_options();
    let mut actions_text = Vec::new();
    for (index, (label, _)) in options
        .iter()
        .enumerate()
        .skip(app.campaign_progress_selected.saturating_sub(3))
        .take(4)
    {
        actions_text.push(format!(
            "{} {label}",
            if index == app.campaign_progress_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if options.is_empty() {
        actions_text.push("No campaign actions are available here.".into());
    }
    actions_text.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Campaign actions",
        actions_text.join("\n"),
        app.theme,
        true,
        0,
    );
    let Some(progress) = &app.engine.state().campaign else {
        render_pane(
            frame,
            details,
            "Campaign",
            "This campaign has no arc rules.",
            app.theme,
            false,
            0,
        );
        return;
    };
    let mut text = vec![
        format!("Arc · {}", progress.active_arc),
        format!("World phase · {}", progress.world_phase),
    ];
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(definition) = app.engine.campaign_rules().definition() {
        for pressure in &definition.pressures {
            if let Some(value) = progress.pressures.get(&pressure.id) {
                text.push(format!("{} · {value}", pressure.title));
            }
        }
    }
    if let Some(preview) = &progress.pending {
        text.push(format!("Next arc · {}", preview.destination));
        for blocker in &preview.blockers {
            text.push(format!("Blocked · {blocker}"));
        }
        for pack in &preview.packs {
            text.push(format!("Unlock · {pack}"));
        }
        for conversation in &preview.companion_conversations {
            text.push(format!("Conversation · {conversation}"));
        }
        for variant in &preview.faction_leaders {
            text.push(format!(
                "Leadership · {} → {}",
                variant.faction, variant.leader
            ));
        }
    }
    for decision in &progress.decisions {
        text.push(format!("Decision · {}", decision.summary));
    }
    if let Some(ending) = &progress.ending {
        text.push(format!("Ending · {}", ending.ending));
        text.push(ending.world.text.clone());
        for passage in ending.companions.values().chain(ending.factions.values()) {
            text.push(passage.text.clone());
        }
    } else if !progress.ending_candidates.is_empty() {
        for candidate in &progress.ending_candidates {
            text.push(format!("Eligible ending · {candidate}"));
        }
    }
    render_pane(
        frame,
        details,
        "Campaign progress",
        text.join("\n"),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn companion_action_lines(app: &App, name: &str, count: usize) -> String {
    let options = app.companion_options();
    let mut lines = vec![format!(
        "{name}  ·  {}/{}",
        app.companion_selected + 1,
        count
    )];
    for (index, (label, _)) in options
        .iter()
        .enumerate()
        .skip(app.companion_action_selected.saturating_sub(2))
        .take(3)
    {
        lines.push(format!(
            "{} {label}",
            if index == app.companion_action_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if options.is_empty() {
        lines.push("No actions available now.".into());
    }
    lines.push("←/→ companion  ↑/↓ select  Enter confirm  Esc return".into());
    lines.join("\n")
}

pub(super) fn render_companions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let companions = app.visible_companions();
    let Some(definition) = companions.get(app.companion_selected) else {
        render_pane(
            frame,
            area,
            "Companions",
            "No companions are known here.",
            app.theme,
            true,
            0,
        );
        return;
    };
    let name = app
        .engine
        .relationship_rules()
        .actor(&definition.actor)
        .map_or(definition.actor.as_str(), |actor| actor.name.as_str());
    render_pane(
        frame,
        actions,
        "Companions",
        companion_action_lines(app, name, companions.len()),
        app.theme,
        true,
        0,
    );
    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(record) = app.engine.state().companions.records.get(&definition.actor) {
        if app.has_companion_conversation(&definition.actor) {
            text.push("New conversation available.".into());
        }
        text.push(format!(
            "{:?} · Loyalty {:+} · Stress {}",
            record.status, record.loyalty, record.stress
        ));
        text.push(format!(
            "Control {:?} · Tactic {:?}",
            record.control, record.tactic
        ));
        if definition
            .aid
            .as_ref()
            .and_then(|aid| aid.slot_level)
            .is_some()
        {
            for (level, slot) in &record.spellcasting.slots {
                text.push(format!(
                    "Level {level} slots {}/{}",
                    slot.current, slot.maximum
                ));
            }
        }
        for (item, quantity) in record.inventory.stacks() {
            text.push(format!(
                "Carried: {quantity} x {}",
                crafting_item_title(app, item)
            ));
        }
        for item in record.inventory.unique_items().values() {
            text.push(format!(
                "Carried: {}",
                crafting_item_title(app, &item.definition_id)
            ));
        }
        if record.warned {
            text.push("Departure warning given.".into());
        }
        if let Ok(proposal) = app.engine.companion_proposal(&definition.actor) {
            text.push(format!(
                "Suggestion · {} · {}",
                app.companion_action_label(proposal.action),
                proposal.reason
            ));
        }
    } else {
        text.push("Available for recruitment when the story conditions are met.".into());
    }
    if let Some(quest) = &definition.personal_quest {
        text.push(format!("Personal quest · {quest}"));
    }
    render_pane(
        frame,
        details,
        "Companion details",
        text.join("\n"),
        app.theme,
        false,
        0,
    );
}

pub(super) fn cohort_text(app: &App) -> String {
    let standings = app.engine.cohort_standings();
    if standings.is_empty() {
        return "No cohorts are configured for this campaign.".to_owned();
    }
    let mut lines = vec!["Standings".to_owned()];
    for (index, standing) in standings.iter().enumerate() {
        lines.push(format!(
            "{}. {}  {} points",
            index + 1,
            standing.title,
            standing.points
        ));
    }
    lines.extend([String::new(), "Recent changes".to_owned()]);
    let ledger = &app.engine.state().cohort_points;
    if ledger.is_empty() {
        lines.push("No points have been recorded.".to_owned());
    }
    for entry in ledger.iter().rev() {
        let title = standings
            .iter()
            .find(|standing| standing.cohort == entry.cohort)
            .map_or(entry.cohort.as_str(), |standing| standing.title.as_str());
        lines.push(format!(
            "Day {}  {title} {:+}  {} (event {})",
            entry.day, entry.amount, entry.reason, entry.source_event
        ));
    }
    lines.join("\n")
}
