//! Companion assignments and conversations.

use super::super::{App, ContentId, GameCommand, GameEvent, Screen};

impl App {
    /// Lists eligible companion goals, assignments, recalls, and summaries.
    pub(crate) fn companion_world_options(
        &self,
    ) -> Vec<(String, storyforge_core::CompanionWorldCommand)> {
        use storyforge_core::{CompanionControl, CompanionWorldCommand as Command, DowntimeKind};
        let social = self.engine.social_rules();
        let rules = &social.companion_world;
        let state = self.engine.state();
        let catalog = rules.catalog();
        let mut candidates = self.companion_goal_options();
        for (actor, record) in &state.companions.records {
            let name = social
                .relationships
                .actor(actor)
                .map_or_else(|| actor.to_string(), |entry| entry.name.clone());
            if record.control == CompanionControl::Autonomous {
                candidates.push((
                    format!("Ask {name} to choose"),
                    Command::ChooseAutonomous {
                        actor: actor.clone(),
                    },
                ));
                continue;
            }
            for activity in &catalog.activities {
                if activity.kind != DowntimeKind::PursueGoal {
                    candidates.push((
                        format!("{name} · {}", activity.title),
                        Command::Assign {
                            actor: actor.clone(),
                            activity: activity.id.clone(),
                            goal: None,
                        },
                    ));
                }
                for goal in catalog.goals.iter().filter(|goal| &goal.actor == actor) {
                    candidates.push((
                        format!("{name} · {} · {}", activity.title, goal.title),
                        Command::Assign {
                            actor: actor.clone(),
                            activity: activity.id.clone(),
                            goal: Some(goal.id.clone()),
                        },
                    ));
                }
            }
        }
        for assignment in state.companion_world.assignments.values() {
            if assignment.status == storyforge_core::AssignmentStatus::Active {
                candidates.push((
                    format!("Recall {} · {}", assignment.actor, assignment.id),
                    Command::Recall {
                        assignment: assignment.id,
                    },
                ));
            }
            if matches!(
                assignment.status,
                storyforge_core::AssignmentStatus::Completed
                    | storyforge_core::AssignmentStatus::Interrupted
            ) && state
                .companion_world
                .summaries
                .get(&assignment.id)
                .is_some_and(|summary| !summary.acknowledged)
            {
                candidates.push((
                    format!("Read return summary · {}", assignment.id),
                    Command::Acknowledge {
                        assignment: assignment.id,
                    },
                ));
            }
        }
        candidates
            .into_iter()
            .filter(|(_, command)| rules.plan(state, &social.relationships, command).is_ok())
            .collect()
    }

    pub(in crate::app) fn companion_goal_options(
        &self,
    ) -> Vec<(String, storyforge_core::CompanionWorldCommand)> {
        use storyforge_core::{CompanionWorldCommand as Command, GoalStatus};
        let state = self.engine.state();
        let mut choices = Vec::new();
        for goal in &self.engine.social_rules().companion_world.catalog().goals {
            match state.companion_world.goals.get(&goal.id) {
                None => choices.push((
                    format!("Start {}", goal.title),
                    Command::StartGoal {
                        goal: goal.id.clone(),
                    },
                )),
                Some(progress) if progress.status == GoalStatus::WaitingForScene => {
                    if let Some(stage) = goal.stages.get(progress.stage) {
                        let scene = progress
                            .help_scene_override
                            .as_ref()
                            .or(stage.help_scene.as_ref());
                        if scene == Some(&state.active_scene) {
                            for choice in &stage.choices {
                                choices.push((
                                    choice.label.clone(),
                                    Command::ResolveGoal {
                                        goal: goal.id.clone(),
                                        choice: choice.id.clone(),
                                    },
                                ));
                            }
                        } else {
                            choices.push((
                                format!("Help with {}", goal.title),
                                Command::OpenGoal {
                                    goal: goal.id.clone(),
                                },
                            ));
                        }
                    }
                }
                Some(_) => {}
            }
        }
        choices
    }

    pub(in crate::app) fn confirm_companion_world(&mut self) {
        let Some((_, command)) = self
            .companion_world_options()
            .get(self.companion_world_selected)
            .cloned()
        else {
            return;
        };
        let opens_scene = matches!(
            command,
            storyforge_core::CompanionWorldCommand::OpenGoal { .. }
                | storyforge_core::CompanionWorldCommand::ResolveGoal { .. }
        );
        let events = self
            .engine
            .dispatch_interactive(GameCommand::CompanionWorld(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        if opens_scene {
            self.screen = Screen::Story;
        }
        self.creation_message = Some("Companion plan updated.".into());
        self.companion_world_selected = self
            .companion_world_selected
            .min(self.companion_world_options().len().saturating_sub(1));
        self.sync_character_from_engine();
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "Companion plan updated, but saving failed: {error}"
            ));
        }
    }

    /// Lists companions encountered in this scene or already recruited.
    pub(crate) fn visible_companions(&self) -> Vec<&storyforge_core::CompanionDefinition> {
        let state = self.engine.state();
        self.engine
            .social_rules()
            .companions
            .definitions()
            .filter(|definition| {
                definition.recruit_scene == state.active_scene
                    || state.companions.records.contains_key(&definition.actor)
            })
            .collect()
    }

    /// Whether the companion has an unread conversation available here.
    pub(crate) fn has_companion_conversation(&self, actor: &ContentId) -> bool {
        self.engine
            .social_rules()
            .companions
            .available_conversations(self.engine.state(), actor)
            .next()
            .is_some()
    }

    pub(crate) fn companion_action_label(
        &self,
        action: storyforge_core::CompanionAction,
    ) -> String {
        use storyforge_core::CompanionAction;
        match action {
            CompanionAction::MoveToward => "Move toward opponent".into(),
            CompanionAction::MoveToObjective => "Move toward objective".into(),
            CompanionAction::Strike => "Strike".into(),
            CompanionAction::Aid => "Aid player".into(),
            CompanionAction::Interact(index) => self
                .engine
                .state()
                .combat
                .as_ref()
                .and_then(|combat| combat.setup.battlefield.as_ref())
                .and_then(|map| map.tactics.as_ref())
                .and_then(|tactics| tactics.interactables.get(usize::from(index)))
                .map_or_else(|| "Use interaction".into(), |item| item.title.clone()),
        }
    }

    /// Returns the available commands for the selected companion.
    #[expect(
        clippy::too_many_lines,
        reason = "the menu presents the legal commands for each companion state"
    )]
    pub(crate) fn companion_options(&self) -> Vec<(String, storyforge_core::CompanionCommand)> {
        use storyforge_core::{
            CompanionCommand as Command, CompanionControl as Control, CompanionStatus as Status,
        };
        let companions = self.visible_companions();
        let Some(definition) = companions.get(self.companion_selected) else {
            return Vec::new();
        };
        let actor = &definition.actor;
        let state = self.engine.state();
        let rules = &self.engine.social_rules().companions;
        let relationships = self.engine.relationship_rules();
        let record = state.companions.records.get(actor);
        let mut options = Vec::new();
        let mut add = |label: String, command: Command| {
            if rules.plan(state, relationships, &command).is_ok() {
                options.push((label, command));
            }
        };
        match record.map(|record| record.status) {
            None | Some(Status::Reserve) => add(
                "Recruit / return to party".into(),
                Command::Recruit {
                    actor: actor.clone(),
                },
            ),
            Some(Status::Departed) => {}
            Some(Status::Active) => add(
                "Move to reserve".into(),
                Command::Reserve {
                    actor: actor.clone(),
                },
            ),
        }
        if let Some(record) = record.filter(|record| record.status != Status::Departed) {
            for conversation in rules.available_conversations(state, actor) {
                add(
                    "New conversation".into(),
                    Command::StartConversation {
                        conversation: conversation.clone(),
                    },
                );
            }
            for control in [Control::Direct, Control::Suggested, Control::Autonomous] {
                add(
                    format!("Control · {control:?}"),
                    Command::SetControl {
                        actor: actor.clone(),
                        control,
                    },
                );
            }
            for &tactic in &definition.tactics {
                add(
                    format!("Tactic · {tactic:?}"),
                    Command::SetTactic {
                        actor: actor.clone(),
                        tactic,
                    },
                );
            }
            for action in relationships
                .actions()
                .filter(|action| &action.actor == actor && rules.is_approval(&action.id))
            {
                add(
                    format!("Approval · {}", action.label),
                    Command::Approve {
                        action: action.id.clone(),
                    },
                );
            }
            add(
                "Review departure".into(),
                Command::EvaluateDeparture {
                    actor: actor.clone(),
                },
            );
            if record.status == Status::Active {
                match record.control {
                    Control::Direct => {
                        if let Ok(actions) = self.engine.companion_actions(actor) {
                            for action in actions {
                                options.insert(
                                    0,
                                    (
                                        format!("Act · {}", self.companion_action_label(action)),
                                        Command::ActDirect {
                                            actor: actor.clone(),
                                            action,
                                        },
                                    ),
                                );
                            }
                        }
                    }
                    Control::Suggested => {
                        if let Ok(proposal) = self.engine.companion_proposal(actor) {
                            options.insert(
                                0,
                                (
                                    format!(
                                        "Confirm · {}",
                                        self.companion_action_label(proposal.action)
                                    ),
                                    Command::ConfirmSuggested { proposal },
                                ),
                            );
                        }
                    }
                    Control::Autonomous => {}
                }
            }
        }
        if self.engine.can_use_companion_foresight(actor) {
            let mut foresight_options = Vec::new();
            for (label, command) in &options {
                let is_strike = match command {
                    Command::ActDirect { action, .. } => {
                        *action == storyforge_core::CompanionAction::Strike
                    }
                    Command::ConfirmSuggested { proposal } => {
                        proposal.action == storyforge_core::CompanionAction::Strike
                    }
                    _ => false,
                };
                if is_strike {
                    for (roll_index, value) in state.foresight_rolls.iter().enumerate() {
                        foresight_options.push((
                            format!("{label} · Foresight {} ({value})", roll_index + 1),
                            Command::WithForesight {
                                command: Box::new(command.clone()),
                                roll_index,
                            },
                        ));
                    }
                }
            }
            options.splice(0..0, foresight_options);
        }
        options
    }

    pub(in crate::app) fn confirm_companion_action(&mut self) {
        let Some((_, command)) = self
            .companion_options()
            .get(self.companion_action_selected)
            .cloned()
        else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Companion(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some("Companion updated.".into());
        self.companion_action_selected = 0;
        self.companion_selected = self
            .companion_selected
            .min(self.visible_companions().len().saturating_sub(1));
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Companion updated, but saving failed: {error}"));
        }
    }
}
