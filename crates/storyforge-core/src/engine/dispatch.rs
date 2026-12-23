//! Apply command events and automatic transitions.

use rand::RngCore;

use super::{
    GameCommand, GameEngine, GameEvent, QuestSchoolCommand, RuntimeRules,
    apply_events_with_campaign_rules, apply_quest_school_event, configure_carrying_weights,
    handle_command_with_rng, handle_game_quest_command, rejected_command,
    validate_headmaster_control,
};

impl GameEngine {
    /// Executes a player command.
    ///
    /// The command itself never modifies the game state directly. Instead it is
    /// converted into one or more events, those events are applied to the
    /// state, and finally they are appended to the event log.
    ///
    /// # Parameters
    ///
    /// * `command` - The player action to execute.
    ///
    /// # Returns
    ///
    /// The list of events produced while handling the command.
    #[allow(clippy::needless_pass_by_value)]
    #[expect(
        clippy::too_many_lines,
        reason = "dispatch coordinates event application and automatic story transitions"
    )]
    pub fn dispatch(&mut self, command: GameCommand) -> Vec<GameEvent> {
        let command_kind = command.kind();
        tracing::debug!(command = command_kind, "game command received");
        let installs_world = matches!(&command, GameCommand::InstallWorld { .. });
        let living_from = self.state.world.as_ref().map(|world| world.clock);
        // The aggregate is installed after character creation. Evaluate then
        // and after changes to the story facts that quest predicates can read.
        let installs_character = matches!(command, GameCommand::InstallCharacterAggregate { .. });
        let routed_command = match &command {
            GameCommand::HeadmasterAction(action) => action.as_ref(),
            other => other,
        };
        let is_quest_command = matches!(routed_command, GameCommand::QuestSchool(command)
            if matches!(command.as_ref(), QuestSchoolCommand::StartQuest { .. } | QuestSchoolCommand::ReevaluateQuests));
        let school_clock_before = self.quest_rules.school().iter().next().and_then(|_| {
            self.state
                .world
                .as_ref()
                .map(|world| world.clock.total_minutes)
        });
        let quest_facts_before = (self.quest_rules.iter().next().is_some()
            && (installs_character || self.state.character.is_some())
            && !is_quest_command)
            .then(|| {
                (
                    self.state.flags.clone(),
                    self.state.scene_history.len(),
                    self.state
                        .world
                        .as_ref()
                        .map(|world| world.clock.total_minutes),
                )
            });

        // Rejected commands must leave the random stream untouched as well.
        let previous_rng = self.rng.clone();
        // Determine what should happen.
        let runtime_rules = RuntimeRules {
            inventory: &self.inventory_rules,
            ruleset: &self.ruleset_catalog,
            loot: &self.loot_rules,
            magic: &self.magic_rules,
            crafting: &self.crafting_rules,
            quests: &self.quest_rules,
            social: &self.social_rules,
            campaign: &self.campaign_rules,
            living_world: Some(&self.living_world),
            shop_locations: self.shop_locations.as_ref(),
        };
        let mut events =
            match validate_headmaster_control(&self.state, &self.ruleset_catalog, &command) {
                Ok(()) => {
                    handle_command_with_rng(&self.state, &command, &runtime_rules, &mut self.rng)
                }
                Err(reason) => rejected_command(reason),
            };
        if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
            tracing::warn!(command = command_kind, "game command rejected");
            self.rng = previous_rng;
            self.state.event_log.extend(events.iter().cloned());
            return events;
        }

        // Apply the resulting events to the game state.
        apply_events_with_campaign_rules(
            &mut self.state,
            &events,
            &self.inventory_rules,
            &self.loot_rules,
            &self.ruleset_catalog,
            &self.magic_rules,
            &self.crafting_rules,
            self.shop_locations.as_ref(),
            &self.quest_rules,
            &self.social_rules,
            &self.campaign_rules,
        );
        configure_carrying_weights(
            &mut self.inventory_rules,
            &self.state,
            &self.ruleset_catalog,
        );

        let living_to = self.state.world.as_ref().map(|world| world.clock);
        let mut living_events = Vec::new();
        if installs_world {
            if let Some(clock) = living_to {
                for activity in &self.living_world.calendar {
                    if let Ok(Some(occurrence)) = activity.occurrence_on(clock.total_minutes / 1440)
                        && occurrence.begins <= clock.total_minutes
                        && clock.total_minutes < occurrence.ends
                    {
                        living_events.push(
                            crate::simulation::LivingWorldEvent::CalendarActivityBegan(occurrence),
                        );
                    }
                }
            }
        } else if let (Some(from), Some(to)) = (living_from, living_to)
            && from != to
        {
            match self.living_world.plan(&self.state, from, to) {
                Ok(planned) => living_events = planned,
                Err(error) => tracing::warn!(%error, "living-world boundary processing failed"),
            }
        }
        for event in living_events {
            crate::simulation::apply_event(&mut self.state, &event, &self.inventory_rules);
            events.push(GameEvent::LivingWorld(event));
        }

        if self.state.world.is_some()
            && (!self.social_rules.companion_world.catalog().goals.is_empty()
                || !self
                    .social_rules
                    .companion_world
                    .catalog()
                    .activities
                    .is_empty())
        {
            match self
                .social_rules
                .companion_world
                .due(&self.state, &self.social_rules.relationships)
            {
                Ok(due) => {
                    for event in due {
                        if self.social_rules.companion_world.apply(
                            &mut self.state,
                            &self.social_rules.relationships,
                            &event,
                        ) {
                            events.push(GameEvent::CompanionWorld(Box::new(event)));
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "companion transitions could not be reconciled");
                }
            }
        }

        let clock_changed = self
            .state
            .world
            .as_ref()
            .map(|world| world.clock.total_minutes)
            != school_clock_before;
        if self.state.character.is_some()
            && self.quest_rules.school().iter().next().is_some()
            && (installs_character || clock_changed)
        {
            events.extend(self.update_school_schedule());
        }

        if self.state.character.is_some()
            && quest_facts_before.is_some_and(|(flags, scene_count, minute)| {
                (installs_character
                    && events.iter().any(|event| {
                        matches!(event, GameEvent::CharacterAggregateInstalled { .. })
                    }))
                    || self.state.scene_history.len() != scene_count
                    || self.state.flags != flags
                    || events.iter().any(|event| {
                        matches!(
                            event,
                            GameEvent::Relationship(_)
                                | GameEvent::Faction(_)
                                | GameEvent::Region(_)
                                | GameEvent::Companion(_)
                                | GameEvent::CompanionWorld(_)
                        )
                    })
                    || self
                        .state
                        .world
                        .as_ref()
                        .map(|world| world.clock.total_minutes)
                        != minute
            })
        {
            let quest_events = handle_game_quest_command(
                &self.state,
                &self.ruleset_catalog,
                &self.quest_rules,
                &self.social_rules.regions,
                &QuestSchoolCommand::ReevaluateQuests,
            );
            for event in &quest_events {
                if let GameEvent::QuestSchool(event) = event {
                    let _ = apply_quest_school_event(
                        &mut self.state,
                        event,
                        &self.ruleset_catalog,
                        &self.quest_rules,
                    );
                }
            }
            events.extend(quest_events);
        }

        // Conversation windows depend on the resulting scene, rest, and quest transitions.
        for offer in self
            .social_rules
            .companions
            .conversation_offers(&self.state, &events)
        {
            self.social_rules.companions.apply(
                &mut self.state,
                &self.social_rules.relationships,
                &self.inventory_rules,
                &offer,
            );
            events.push(GameEvent::Companion(Box::new(offer)));
        }

        // Preserve a history of everything that happened.
        self.state.event_log.extend(events.iter().cloned());

        if events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatStarted { .. } | GameEvent::CombatRoundAdvanced { .. }
            )
        }) {
            let actors: Vec<_> = self
                .state
                .companions
                .records
                .iter()
                .filter(|(_, record)| {
                    record.status == crate::CompanionStatus::Active
                        && record.control == crate::CompanionControl::Autonomous
                })
                .map(|(actor, _)| actor.clone())
                .collect();
            for actor in actors {
                if self.companion_proposal(&actor).is_ok() {
                    events.extend(self.dispatch(GameCommand::Companion(Box::new(
                        crate::CompanionCommand::ActAutonomous { actor },
                    ))));
                }
            }
        }

        for event in &events {
            if let GameEvent::SceneEntered { from, to } = event {
                tracing::info!(previous_scene = %from, scene = %to, "scene changed");
            }
        }
        events
    }

    pub(super) fn update_school_schedule(&mut self) -> Vec<GameEvent> {
        let events = handle_game_quest_command(
            &self.state,
            &self.ruleset_catalog,
            &self.quest_rules,
            &self.social_rules.regions,
            &QuestSchoolCommand::UpdateClasses,
        );
        for event in &events {
            if let GameEvent::QuestSchool(event) = event {
                let _ = apply_quest_school_event(
                    &mut self.state,
                    event,
                    &self.ruleset_catalog,
                    &self.quest_rules,
                );
            }
        }
        events
    }

    /// Returns the next deterministic random `u32`.
    ///
    /// The sequence is entirely determined by the seed supplied when the
    /// `GameEngine` was created, making gameplay reproducible in tests.
    #[must_use]
    pub fn next_random_u32(&mut self) -> u32 {
        self.state.rng_counter = self.state.rng_counter.saturating_add(1);
        self.rng.next_u32()
    }
}
