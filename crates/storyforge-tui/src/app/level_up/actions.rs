//! Level-up selection and command submission.

use super::super::{
    App, ContentId, Focus, GameCommand, GameEvent, LevelUpMode, LevelUpSpellReplacement,
    LevelUpWorkflow, Screen,
};

impl App {
    /// Moves the cursor within the currently visible level-up spell choices.
    pub(in crate::app) fn move_level_up_selection(&mut self, direction: isize) {
        let count = match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Class) => self
                .level_up
                .as_ref()
                .map_or(0, |workflow| workflow.class_options.len()),
            Some(LevelUpMode::Metamagic) => self.level_up_metamagic_candidates().len(),
            Some(LevelUpMode::FeatureChoices(_)) => self.level_up_feature_choice_candidates().len(),
            Some(_) => self.level_up_candidates().len(),
            None => 0,
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        if count == 0 {
            workflow.selected = 0;
        } else {
            workflow.selected = workflow
                .selected
                .saturating_add_signed(direction)
                .min(count - 1);
        }
    }

    /// Cycles between new spells, replacements, and the review pane.
    pub(in crate::app) fn cycle_level_up_mode(&mut self) {
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        let modes = Self::level_up_modes_for(workflow);
        let current = modes
            .iter()
            .position(|mode| *mode == workflow.mode)
            .unwrap_or(0);
        workflow.mode = modes[(current + 1) % modes.len()];
        workflow.selected = if workflow.mode == LevelUpMode::Class {
            workflow
                .class_options
                .iter()
                .position(|id| id == &workflow.class_id)
                .unwrap_or(0)
        } else {
            0
        };
        workflow.message = None;
    }

    /// Adds or removes the highlighted choice from the current draft section.
    pub(in crate::app) fn confirm_level_up_selection(&mut self) {
        match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Review) => self.dispatch_level_up(),
            Some(LevelUpMode::Class) => self.confirm_level_up_class(),
            Some(mode) => self.toggle_level_up_selection(mode),
            None => {}
        }
    }

    pub(in crate::app) fn confirm_level_up_class(&mut self) {
        let Some(workflow) = self.level_up.as_ref() else {
            return;
        };
        let Some(class_id) = workflow.class_options.get(workflow.selected).cloned() else {
            return;
        };
        if class_id == workflow.class_id {
            self.cycle_level_up_mode();
            return;
        }
        match self.create_level_up_workflow(Some(&class_id)) {
            Ok(mut next) => {
                next.mode = Self::level_up_modes_for(&next)
                    .into_iter()
                    .find(|mode| *mode != LevelUpMode::Class)
                    .unwrap_or(LevelUpMode::Review);
                next.selected = 0;
                self.level_up = Some(next);
            }
            Err(reason) => {
                if let Some(workflow) = self.level_up.as_mut() {
                    workflow.message = Some(reason);
                }
            }
        }
    }

    pub(in crate::app) fn toggle_level_up_selection(&mut self, mode: LevelUpMode) {
        let selected_index = self
            .level_up
            .as_ref()
            .map_or(0, |workflow| workflow.selected);
        let selected_id = match mode {
            LevelUpMode::Metamagic => self
                .level_up_metamagic_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            LevelUpMode::FeatureChoices(_) => self
                .level_up_feature_choice_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            _ => self
                .level_up_candidates()
                .get(selected_index)
                .map(|spell| spell.id.clone()),
        };
        let Some(selected_id) = selected_id else {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(match mode {
                    LevelUpMode::Metamagic => {
                        "No unlearned Metamagic options are available.".to_owned()
                    }
                    LevelUpMode::FeatureChoices(_) => {
                        "No eligible class or school options are available.".to_owned()
                    }
                    _ => "No eligible spells are available in this section.".to_owned(),
                });
            }
            return;
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        workflow.message = None;
        match mode {
            LevelUpMode::Cantrips => {
                if let Some(index) = workflow
                    .selection
                    .new_cantrips
                    .iter()
                    .position(|selected| selected == &selected_id)
                {
                    workflow.selection.new_cantrips.remove(index);
                } else if workflow.selection.new_cantrips.len() < workflow.cantrips_required {
                    workflow.selection.new_cantrips.push(selected_id);
                } else {
                    workflow.message = Some(format!(
                        "Choose exactly {} new cantrip(s).",
                        workflow.cantrips_required
                    ));
                }
            }
            LevelUpMode::Spells => {
                if let Some(index) = workflow
                    .selection
                    .new_spells
                    .iter()
                    .position(|selected| selected == &selected_id)
                {
                    workflow.selection.new_spells.remove(index);
                } else if workflow.selection.new_spells.len() < workflow.spells_required {
                    workflow.selection.new_spells.push(selected_id);
                } else {
                    workflow.message = Some(format!(
                        "Choose exactly {} new leveled spell(s).",
                        workflow.spells_required
                    ));
                }
            }
            LevelUpMode::Replacements => {
                if workflow.pending_replacement_source.is_none() {
                    workflow.pending_replacement_source = Some(selected_id);
                } else if workflow.selection.replacements.len() < workflow.replacements_allowed
                    && let Some(previous) = workflow.pending_replacement_source.take()
                {
                    workflow
                        .selection
                        .replacements
                        .push(LevelUpSpellReplacement {
                            previous,
                            replacement: selected_id,
                        });
                }
            }
            LevelUpMode::Metamagic => Self::toggle_level_up_metamagic(workflow, selected_id),
            LevelUpMode::FeatureChoices(index) => {
                Self::toggle_level_up_feature_choice(workflow, index, selected_id);
            }
            LevelUpMode::Class | LevelUpMode::Review => {}
        }
        workflow.selected = 0;
    }

    pub(in crate::app) fn toggle_level_up_metamagic(
        workflow: &mut LevelUpWorkflow,
        option_id: ContentId,
    ) {
        if let Some(index) = workflow
            .selection
            .new_metamagic
            .iter()
            .position(|selected| selected == &option_id)
        {
            workflow.selection.new_metamagic.remove(index);
        } else if workflow.selection.new_metamagic.len() < workflow.metamagic_required {
            workflow.selection.new_metamagic.push(option_id);
        } else {
            workflow.message = Some(format!(
                "Choose exactly {} new Metamagic option(s).",
                workflow.metamagic_required
            ));
        }
    }

    pub(in crate::app) fn toggle_level_up_feature_choice(
        workflow: &mut LevelUpWorkflow,
        index: usize,
        option_id: ContentId,
    ) {
        let Some(grant) = workflow.feature_choices.get(index) else {
            return;
        };
        let category = grant.category.clone();
        let maximum = usize::from(grant.maximum);
        let selected = workflow
            .selection
            .new_feature_choices
            .entry(category.clone())
            .or_default();
        if let Some(position) = selected.iter().position(|id| id == &option_id) {
            selected.remove(position);
            if selected.is_empty() {
                workflow.selection.new_feature_choices.remove(&category);
            }
        } else if selected.len() < maximum {
            selected.push(option_id);
        } else {
            workflow.message = Some(format!(
                "Choose at most {maximum} option(s) from `{category}`."
            ));
        }
    }

    /// Removes the highlighted new pick or cancels/removes the last replacement.
    pub(in crate::app) fn remove_level_up_selection(&mut self) {
        let selected_index = self
            .level_up
            .as_ref()
            .map_or(0, |workflow| workflow.selected);
        let selected_id = match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Metamagic) => self
                .level_up_metamagic_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            Some(LevelUpMode::FeatureChoices(_)) => self
                .level_up_feature_choice_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            Some(_) => self
                .level_up_candidates()
                .get(selected_index)
                .map(|spell| spell.id.clone()),
            None => None,
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        workflow.message = None;
        match workflow.mode {
            LevelUpMode::Class => {}
            LevelUpMode::Cantrips => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_cantrips
                        .retain(|spell| spell != &selected_id);
                }
            }
            LevelUpMode::Spells => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_spells
                        .retain(|spell| spell != &selected_id);
                }
            }
            LevelUpMode::Replacements => {
                if workflow.pending_replacement_source.take().is_none() {
                    workflow.selection.replacements.pop();
                }
            }
            LevelUpMode::Metamagic => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_metamagic
                        .retain(|option| option != &selected_id);
                }
            }
            LevelUpMode::FeatureChoices(index) => {
                if let Some(category) = workflow
                    .feature_choices
                    .get(index)
                    .map(|grant| grant.category.clone())
                    && let Some(selected_id) = selected_id
                {
                    let remove_category = if let Some(selected) =
                        workflow.selection.new_feature_choices.get_mut(&category)
                    {
                        selected.retain(|option| option != &selected_id);
                        selected.is_empty()
                    } else {
                        false
                    };
                    if remove_category {
                        workflow.selection.new_feature_choices.remove(&category);
                    }
                }
            }
            LevelUpMode::Review => {
                workflow.selection.replacements.pop();
                workflow.pending_replacement_source = None;
            }
        }
        workflow.selected = 0;
    }

    /// Applies the staged spell choices through the authoritative core command.
    pub(in crate::app) fn dispatch_level_up(&mut self) {
        let Some(workflow) = self.level_up.as_ref() else {
            return;
        };
        if workflow.pending_replacement_source.is_some() {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(
                    "Choose a replacement spell or press Backspace to cancel this exchange."
                        .to_owned(),
                );
            }
            return;
        }
        if workflow.selection.new_cantrips.len() != workflow.cantrips_required
            || workflow.selection.new_spells.len() != workflow.spells_required
            || workflow.selection.new_metamagic.len() != workflow.metamagic_required
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!(
                    "Complete the required picks first: cantrips {}/{}, spells {}/{}, Metamagic {}/{}.",
                    workflow.selection.new_cantrips.len(),
                    workflow.cantrips_required,
                    workflow.selection.new_spells.len(),
                    workflow.spells_required,
                    workflow.selection.new_metamagic.len(),
                    workflow.metamagic_required
                ));
            }
            return;
        }
        if let Some((category, minimum, maximum, count)) =
            self.first_incomplete_level_up_feature_choice()
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!(
                    "Choose {minimum} to {maximum} option(s) from `{category}` before Review."
                ));
                if count < usize::from(minimum) {
                    workflow.mode = LevelUpMode::FeatureChoices(
                        workflow
                            .feature_choices
                            .iter()
                            .position(|candidate| candidate.category == category)
                            .unwrap_or(0),
                    );
                }
            }
            return;
        }

        let selection = workflow.selection.clone();
        let events = self
            .engine
            .dispatch_interactive(GameCommand::LevelUp(Box::new(selection)));
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        });
        if let Some(reason) = rejection {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!("Level-up rejected: {reason}"));
            }
            return;
        }
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CharacterLeveledUp { .. }))
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some("The level-up command produced no change.".to_owned());
            }
            return;
        }

        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.level_up = None;
        self.screen = Screen::Story;
        self.select_focus(Focus::Actions);
        self.creation_message = match self.persist_save() {
            Ok(()) => Some("Class level and progression updated.".to_owned()),
            Err(error) => Some(format!("Level-up succeeded, but save failed: {error}")),
        };
    }

    pub(in crate::app) fn first_incomplete_level_up_feature_choice(
        &self,
    ) -> Option<(ContentId, u8, u8, usize)> {
        let workflow = self.level_up.as_ref()?;
        workflow
            .feature_choices
            .iter()
            .enumerate()
            .find_map(|(index, grant)| {
                let minimum = self.level_up_feature_choice_minimum(index);
                let count = workflow
                    .selection
                    .new_feature_choices
                    .get(&grant.category)
                    .map_or(0, Vec::len);
                (count < usize::from(minimum) || count > usize::from(grant.maximum))
                    .then(|| (grant.category.clone(), minimum, grant.maximum, count))
            })
    }
}
