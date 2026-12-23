//! Resource discovery and gathering.

use super::super::{App, GameCommand, GameEvent};

impl App {
    /// Returns authored resources at the current stationary location.
    pub(crate) fn resources_here(
        &self,
    ) -> Vec<&storyforge_core::simulation::ResourceNodeDefinition> {
        let Some(world) = self.engine.state().world.as_ref() else {
            return Vec::new();
        };
        if world.journey.is_some() {
            return Vec::new();
        }
        self.campaign
            .iter()
            .flat_map(|campaign| &campaign.living_world.resources)
            .filter(|node| node.location == world.current_location)
            .collect()
    }

    pub(in crate::app) fn gather_selected_resource(&mut self) {
        let Some(node) = self
            .resources_here()
            .get(self.resource_selected)
            .map(|node| node.id.clone())
        else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::GatherResource { node });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = Some("Resource gathered.".into());
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Resource gathered, but saving failed: {error}"));
        }
    }
}
