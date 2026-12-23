//! World routes and travel commands.

use super::super::{App, GameCommand, GameEvent};

impl App {
    /// Moves the map route cursor and keeps it within the available routes.
    pub(in crate::app) fn move_world_route(&mut self, direction: isize) {
        let count = self.available_routes().len();
        if count == 0 {
            self.world_route_selected = 0;
            return;
        }
        self.world_route_selected = self
            .world_route_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Starts the highlighted route from the map screen.
    pub(in crate::app) fn start_selected_travel(&mut self) {
        let routes = self.available_routes();
        let Some(route) = routes.get(self.world_route_selected) else {
            return;
        };
        let Some(destination) = self.campaign.as_ref().and_then(|campaign| {
            campaign
                .world
                .locations
                .iter()
                .find(|location| location.id == route.to)
        }) else {
            return;
        };
        let setup = storyforge_core::JourneySetup {
            route_id: route.id.clone(),
            from: route.from.clone(),
            to: route.to.clone(),
            distance: route.distance,
            event_slots: route.event_slots.clone(),
            destination_can_rest: destination.can_rest,
            difficult_terrain: route.difficult_terrain,
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::StartTravelAtPace {
                journey: Box::new(setup),
                pace: self.travel_pace,
            });
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            let _ = self.persist_save();
        }
    }

    /// Returns the active campaign's optional travel pace rules.
    pub(crate) fn travel_pace_rules(&self) -> Option<&storyforge_core::TravelPaceRules> {
        self.campaign.as_ref()?.ruleset.catalog.travel_pace.as_ref()
    }

    /// Returns the selected pace's segment duration for the route's terrain.
    pub(crate) fn travel_segment_minutes(
        &self,
        regional_percent: u16,
        difficult_terrain: bool,
    ) -> u16 {
        self.engine
            .travel_segment_minutes(self.travel_pace, regional_percent, difficult_terrain)
    }
}
