//! Relationship, rumor, faction, and region interactions.

use super::super::{App, BTreeMap, ContentId, GameCommand, GameEvent, Screen};

impl App {
    /// Lists interactions and undisclosed discussions available in this scene.
    pub(crate) fn relationship_options(
        &self,
    ) -> Vec<(ContentId, String, storyforge_core::RelationshipCommand)> {
        use storyforge_core::RelationshipCommand;
        let state = self.engine.state();
        let rules = self.engine.relationship_rules();
        let mut options = Vec::new();
        let mut present = BTreeMap::new();
        for action in rules.actions().filter(|action| {
            action.scene == state.active_scene
                && self.campaign.as_ref().is_none_or(|campaign| {
                    campaign.living_world.actor_present(state, &action.actor)
                })
                && !self
                    .engine
                    .social_rules()
                    .companions
                    .is_approval(&action.id)
        }) {
            if let Some(actor) = rules.actor(&action.actor) {
                present.insert(actor.id.clone(), actor.name.clone());
                options.push((
                    actor.id.clone(),
                    format!("{} · {}", actor.name, action.label),
                    RelationshipCommand::Interact {
                        action: action.id.clone(),
                    },
                ));
            }
        }
        for (actor, name) in present {
            if let Some(entry) = state.relationships.actors.get(&actor) {
                for memory in &entry.memories {
                    let command = RelationshipCommand::MarkMemoryDiscussed {
                        actor: actor.clone(),
                        memory: memory.id.clone(),
                        source_event: memory.source_event,
                    };
                    if rules.plan(state, &command).is_ok() {
                        options.push((
                            actor.clone(),
                            format!("Discuss with {name} · {}", memory.summary),
                            command,
                        ));
                    }
                }
            }
        }
        for (actor, name) in self.engine.veela_charm_options() {
            options.push((
                actor.clone(),
                format!("Use Veela Charm · {name}"),
                RelationshipCommand::UseVeelaCharm { actor },
            ));
        }
        options.extend(self.gift_options());
        for milestone in rules.milestones() {
            let command = RelationshipCommand::ClaimMilestone {
                milestone: milestone.id.clone(),
            };
            if rules.plan(state, &command).is_ok()
                && self.campaign.as_ref().is_none_or(|campaign| {
                    campaign.living_world.actor_present(state, &milestone.actor)
                })
                && let Some(actor) = rules.actor(&milestone.actor)
            {
                options.push((
                    actor.id.clone(),
                    format!("{} · {:?}", actor.name, milestone.kind),
                    command,
                ));
            }
        }
        options.extend(self.rumor_options());
        options
    }

    pub(in crate::app) fn rumor_options(
        &self,
    ) -> Vec<(ContentId, String, storyforge_core::RelationshipCommand)> {
        use storyforge_core::RelationshipCommand;

        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let world = &campaign.living_world;
        let state = self.engine.state();
        let relationships = self.engine.relationship_rules();
        let mut options = Vec::new();
        for (actor, knowledge) in world.rumors.available(world, state) {
            if let Some(speaker) = relationships.actor(actor) {
                options.push((
                    actor.clone(),
                    format!("{} · Listen to a report", speaker.name),
                    RelationshipCommand::ListenRumor {
                        actor: actor.clone(),
                        rumor: knowledge.rumor.clone(),
                    },
                ));
            }
        }
        for (actor, reports) in &state.living_world.rumors.known_by_actor {
            let Some(speaker) = relationships.actor(actor) else {
                continue;
            };
            for rumor in reports.keys() {
                for evidence in &world.rumors.evidence {
                    if world
                        .rumors
                        .plan_disprove(world, state, actor, rumor, &evidence.id)
                        .is_ok()
                    {
                        options.push((
                            actor.clone(),
                            format!("{} · Present evidence", speaker.name),
                            RelationshipCommand::DisproveRumor {
                                actor: actor.clone(),
                                rumor: rumor.clone(),
                                evidence: evidence.id.clone(),
                            },
                        ));
                    }
                }
            }
        }
        options
    }

    pub(in crate::app) fn gift_options(
        &self,
    ) -> Vec<(ContentId, String, storyforge_core::RelationshipCommand)> {
        use storyforge_core::{GiftPreference, RelationshipCommand};

        let state = self.engine.state();
        let rules = self.engine.relationship_rules();
        let inventory = self.engine.inventory_rules();
        let mut options = Vec::new();
        for actor in rules.actors() {
            let Some(profile) = rules.gift_profile(&actor.id) else {
                continue;
            };
            if self
                .campaign
                .as_ref()
                .is_some_and(|campaign| !campaign.living_world.actor_present(state, &actor.id))
            {
                continue;
            }
            if profile.scene != state.active_scene
                || state.world.as_ref().is_none_or(|world| {
                    world.journey.is_some()
                        || profile
                            .location
                            .as_ref()
                            .is_some_and(|location| location != &world.current_location)
                })
            {
                continue;
            }
            for item in state.inventory.stacks().keys() {
                if inventory.get(item).is_none_or(|rule| rule.quest_item) {
                    continue;
                }
                let title = self
                    .campaign
                    .as_ref()
                    .and_then(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .items
                            .iter()
                            .find(|entry| &entry.id == item)
                    })
                    .map_or_else(|| item.to_string(), |entry| entry.title.clone());
                let risk = match rules.plan_gift(state, &actor.id, item, inventory) {
                    Ok(gift) => match gift.record.preference {
                        GiftPreference::Loved | GiftPreference::Liked => "likely welcome",
                        GiftPreference::Neutral => "uncertain",
                        GiftPreference::Disliked | GiftPreference::Hated => "may offend",
                    },
                    Err(_) => "unavailable",
                };
                options.push((
                    actor.id.clone(),
                    format!("Offer {title} to {} · {risk}", actor.name),
                    RelationshipCommand::GiveGift {
                        actor: actor.id.clone(),
                        item: item.clone(),
                    },
                ));
            }
        }
        options
    }

    /// Returns the selected faction and its available authored actions.
    pub(crate) fn selected_faction(&self) -> Option<&storyforge_core::FactionDefinition> {
        self.engine
            .social_rules()
            .factions
            .factions()
            .nth(self.faction_selected)
    }

    /// Lists the selected faction's actions for the current scene.
    pub(crate) fn faction_actions(&self) -> Vec<&storyforge_core::FactionAction> {
        let Some(faction) = self.selected_faction() else {
            return Vec::new();
        };
        self.engine
            .social_rules()
            .factions
            .actions()
            .filter(|action| {
                action.faction == faction.id && action.scene == self.engine.state().active_scene
            })
            .collect()
    }

    /// Lists regional actions that can be resolved in the current state.
    pub(crate) fn regional_options(&self) -> Vec<(String, storyforge_core::RegionCommand)> {
        use storyforge_core::{RegionCommand, RegionEvent};
        let social = self.engine.social_rules();
        let state = self.engine.state();
        let catalog = social.regions.catalog();
        catalog
            .actions
            .iter()
            .map(|action| {
                (
                    action.label.clone(),
                    RegionCommand::ApplyAction {
                        action: action.id.clone(),
                    },
                )
            })
            .chain(catalog.incomes.iter().map(|income| {
                (
                    format!("Claim {}", income.id),
                    RegionCommand::ClaimIncome {
                        source: income.id.clone(),
                    },
                )
            }))
            .chain(catalog.assets.iter().map(|asset| {
                (
                    format!("Request {}", asset.id),
                    RegionCommand::RequestAsset {
                        asset: asset.id.clone(),
                    },
                )
            }))
            .filter_map(|(label, command)| {
                let events = social
                    .regions
                    .plan(state, &social.factions, &command)
                    .ok()?;
                let label = events
                    .iter()
                    .find_map(|event| match event {
                        RegionEvent::IncomeClaimed { amount, .. } => {
                            Some(format!("{label} · {amount}"))
                        }
                        _ => None,
                    })
                    .unwrap_or(label);
                Some((label, command))
            })
            .collect()
    }

    pub(in crate::app) fn confirm_regional_action(&mut self) {
        let Some((_, command)) = self.regional_options().get(self.region_selected).cloned() else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Region(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = Some("Regional history updated.".into());
        self.region_selected = self
            .region_selected
            .min(self.regional_options().len().saturating_sub(1));
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Region updated, but saving failed: {error}"));
        }
    }

    pub(in crate::app) fn confirm_faction_action(&mut self) {
        let Some(action) = self
            .faction_actions()
            .get(self.faction_action_selected)
            .map(|action| action.id.clone())
        else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Faction(Box::new(
                storyforge_core::FactionCommand::Apply { action },
            )));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = Some("Faction history updated.".into());
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Faction updated, but saving failed: {error}"));
        }
    }

    pub(in crate::app) fn confirm_relationship_action(&mut self) {
        let Some((_, _, command)) = self
            .relationship_options()
            .get(self.relationship_selected)
            .cloned()
        else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Relationship(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        if events.iter().any(|event| matches!(event,
            GameEvent::Relationship(event) if matches!(event.as_ref(), storyforge_core::RelationshipEvent::MilestoneReached { .. })
        )) {
            self.screen = Screen::Story;
        }
        self.creation_message = Some(
            events
                .iter()
                .find_map(|event| match event {
                    GameEvent::LivingWorld(
                        storyforge_core::simulation::LivingWorldEvent::Rumor(event),
                    ) => match event.as_ref() {
                        storyforge_core::simulation::RumorEvent::Heard { knowledge, .. } => self
                            .campaign
                            .as_ref()?
                            .living_world
                            .rumors
                            .text(&knowledge.rumor, &knowledge.variant)
                            .map(str::to_owned),
                        storyforge_core::simulation::RumorEvent::Disproved { .. } => {
                            Some("The evidence settles the report with this speaker.".into())
                        }
                        _ => None,
                    },
                    GameEvent::Relationship(event) => match event.as_ref() {
                        storyforge_core::RelationshipEvent::GiftGiven(gift) => {
                            Some(gift.comment.clone())
                        }
                        storyforge_core::RelationshipEvent::VeelaCharmResolved {
                            actor,
                            success,
                            ..
                        } => {
                            let name = self
                                .engine
                                .relationship_rules()
                                .actor(actor)
                                .map_or("The actor", |actor| actor.name.as_str());
                            Some(if *success {
                                format!("{name} resists Veela Charm.")
                            } else {
                                format!("{name} is charmed for one hour and will remember it.")
                            })
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .unwrap_or_else(|| "Relationship updated.".to_owned()),
        );
        self.relationship_selected = self
            .relationship_selected
            .min(self.relationship_options().len().saturating_sub(1));
        if let Err(error) = self.persist_save() {
            self.creation_message =
                Some(format!("Relationship updated, but saving failed: {error}"));
        }
    }
}
