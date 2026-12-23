//! Visible scenes, quests, routes, and journal sections.

use super::{App, ContentId, JournalTab, SceneDefinition};

impl App {
    /// Returns the scene definition that matches the engine's active scene.
    #[must_use]
    pub(crate) fn active_scene(&self) -> Option<&SceneDefinition> {
        self.campaign
            .as_ref()
            .and_then(|campaign| campaign.scene(&self.engine.state().active_scene))
    }

    /// Returns journal tabs available to the current character.
    pub(crate) fn available_journal_tabs(&self) -> Vec<JournalTab> {
        let can_recall = self.campaign.as_ref().is_some_and(|campaign| {
            self.engine
                .state()
                .character
                .as_ref()
                .is_some_and(|character| {
                    storyforge_core::scene_recall_days(character, &campaign.ruleset.catalog)
                        .is_some()
                })
        });
        JournalTab::ALL
            .into_iter()
            .filter(|tab| *tab != JournalTab::Memories || can_recall)
            .collect()
    }

    /// Pairs authored journal text with progress from the current run.
    pub(crate) fn tracked_quests(
        &self,
    ) -> impl Iterator<
        Item = (
            &storyforge_core::QuestDefinition,
            &storyforge_core::QuestProgress,
        ),
    > {
        self.campaign
            .iter()
            .flat_map(|campaign| &campaign.quests.quests)
            .filter_map(|quest| {
                let progress = self.engine.state().quests.get(&quest.id)?;
                (progress.state != storyforge_core::QuestState::Hidden).then_some((quest, progress))
            })
    }

    /// Returns routes leaving the authoritative current location.
    pub(crate) fn available_routes(&self) -> Vec<&storyforge_content::RouteDefinition> {
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let Some(world) = &self.engine.state().world else {
            return Vec::new();
        };
        campaign
            .world
            .routes
            .iter()
            .filter(|route| route.from == world.current_location)
            .collect()
    }

    /// Returns the display title for a world location.
    pub(crate) fn location_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .world
                    .locations
                    .iter()
                    .find(|location| &location.id == id)
            })
            .map_or_else(|| id.to_string(), |location| location.title.clone())
    }

    /// Returns campaign recipes known by the current character.
    #[must_use]
    pub(crate) fn known_crafting_recipes(&self) -> Vec<&storyforge_core::RecipeDefinition> {
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        campaign
            .recipes
            .recipes
            .iter()
            .filter(|recipe| self.engine.state().known_recipes.contains(&recipe.id))
            .collect()
    }
}
