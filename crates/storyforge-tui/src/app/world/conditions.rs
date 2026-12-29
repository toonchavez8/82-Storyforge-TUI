//! World conditions and appearance changes.

use super::super::{App, ContentId, Focus, GameCommand, GameEvent, Screen};

impl App {
    pub(in crate::app) fn open_metamorph_magic(&mut self) {
        if !self.engine.metamorph_magic_available() {
            return;
        }
        self.screen = Screen::MetamorphMagic;
        self.metamorph_selected = 0;
        self.metamorph_editing = false;
        self.creation_message = None;
        self.select_focus(Focus::Actions);
    }

    pub(in crate::app) fn open_condition_appearance(&mut self) {
        if self.engine.appearance_conditions().is_empty() {
            return;
        }
        self.screen = Screen::ConditionAppearance;
        self.appearance_editor.selected = 0;
        self.appearance_editor.editing = false;
        self.creation_message = None;
        self.select_focus(Focus::Actions);
    }

    pub(in crate::app) fn edit_condition_appearance(&mut self) {
        if let Some((_, description)) = self
            .engine
            .appearance_conditions()
            .get(self.appearance_editor.selected)
        {
            self.appearance_editor.input = description.clone().unwrap_or_default();
            self.appearance_editor.editing = true;
        }
    }

    pub(in crate::app) fn save_condition_appearance(&mut self) {
        let Some((condition, _)) = self
            .engine
            .appearance_conditions()
            .get(self.appearance_editor.selected)
            .cloned()
        else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::DescribeConditionAppearance {
                condition,
                description: self.appearance_editor.input.trim().to_owned(),
            });
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.appearance_editor.editing = false;
        self.screen = Screen::Story;
        self.creation_message = None;
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Appearance changed, but saving failed: {error}"));
        }
    }

    pub(in crate::app) fn apply_metamorph_magic(
        &mut self,
        change: storyforge_core::MetamorphChange,
    ) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::UseMetamorphMagic { change });
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.metamorph_editing = false;
        self.screen = Screen::Story;
        self.creation_message = None;
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "Transformation saved in play, but saving failed: {error}"
            ));
        }
    }

    pub(in crate::app) fn confirm_metamorph_magic(&mut self) {
        match self.metamorph_selected {
            0 => {
                self.metamorph_input = self
                    .engine
                    .state()
                    .character
                    .as_ref()
                    .and_then(|character| character.transformed_appearance.clone())
                    .unwrap_or_default();
                self.metamorph_editing = true;
            }
            1 => self.apply_metamorph_magic(storyforge_core::MetamorphChange::Appearance(None)),
            2 => {
                let enabled = self
                    .engine
                    .state()
                    .character
                    .as_ref()
                    .is_some_and(|character| character.aquatic_adaptation);
                self.apply_metamorph_magic(storyforge_core::MetamorphChange::Aquatic(!enabled));
            }
            _ => {}
        }
    }

    pub(in crate::app) fn open_world_conditions(&mut self) {
        if self.world_action_removable_conditions().is_empty() {
            return;
        }
        self.screen = Screen::WorldConditions;
        self.world_condition_selected = 0;
        self.character_open = false;
        self.inventory_open = false;
        self.creation_message = None;
        self.select_focus(Focus::Actions);
    }

    pub(in crate::app) fn dismiss_selected_world_condition(&mut self) {
        let Some(condition) = self
            .world_action_removable_conditions()
            .get(self.world_condition_selected)
            .cloned()
        else {
            return;
        };
        let (title, cost) = self
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == condition)
            })
            .map_or_else(
                || (condition.to_string(), "an action"),
                |definition| {
                    let cost = if definition
                        .tags
                        .contains(&storyforge_core::ConditionTag::BonusActionRemovable)
                    {
                        "a bonus action"
                    } else {
                        "an action"
                    };
                    (definition.title.clone(), cost)
                },
            );
        let events = self
            .engine
            .dispatch_interactive(GameCommand::DismissWorldCondition { condition });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.world_condition_selected = self.world_condition_selected.min(
            self.world_action_removable_conditions()
                .len()
                .saturating_sub(1),
        );
        self.creation_message = Some(format!("Dismissed {title} with {cost}."));
        if let Err(error) = self.persist_save() {
            self.creation_message =
                Some(format!("Condition dismissed, but the save failed: {error}"));
        }
    }

    /// Advances or rests in the world and saves after a successful action.
    pub(in crate::app) fn dispatch_world_command(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        self.sync_character_from_engine();
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            let _ = self.persist_save();
        }
    }

    pub(in crate::app) fn dispatch_magical_adrenaline(&mut self) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::UseMagicalAdrenaline);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = events.iter().find_map(|event| match event {
            GameEvent::MagicalAdrenalineUsed {
                previous_hp,
                current_hp,
                current_hit_dice,
                current_uses,
                ..
            } => Some(format!(
                "Magical Adrenaline restored {} HP; {} Hit Dice and {} uses remain.",
                current_hp.saturating_sub(*previous_hp),
                current_hit_dice.current,
                current_uses.current
            )),
            _ => None,
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        }
    }

    /// Applies Tactical Mind to the most recent failed active check.
    pub(in crate::app) fn dispatch_tactical_mind(&mut self) {
        let Some((feature_index, _)) = self.engine.tactical_mind_options().first().copied() else {
            self.creation_message = Some(
                "Tactical Mind needs a failed active check and an available Second Wind use."
                    .to_owned(),
            );
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::UseTacticalMind { feature_index });
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = events.iter().find_map(|event| match event {
            GameEvent::TacticalMindApplied {
                roll,
                current_check,
                current_resource,
                ..
            } => Some(format!(
                "Tactical Mind added {}. Check total {}: {}; {} Second Wind uses remain.",
                roll.total,
                current_check.total,
                if current_check.success {
                    "success"
                } else {
                    "failure"
                },
                current_resource.current
            )),
            _ => None,
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        }
    }
}

impl App {
    /// Conditions the active ruleset permits the player to dismiss outside a duel.
    pub(crate) fn world_action_removable_conditions(&self) -> Vec<ContentId> {
        self.engine.world_action_removable_conditions()
    }
}
