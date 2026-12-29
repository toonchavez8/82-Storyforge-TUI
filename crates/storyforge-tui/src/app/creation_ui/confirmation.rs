//! Confirm legacy and configured creation steps through the core.

use super::super::{
    App, CastingStyle, CharacterAggregate, CharacterChoiceKind, CreationCommand, CreationStage,
    CreationStepKind, Focus, GameCommand, GameEvent, Screen, complete_character,
    complete_configured_character,
};

impl App {
    /// Applies Enter to the active creation control without duplicating core rules.
    #[allow(clippy::too_many_lines)]
    pub(in crate::app) fn confirm_creation(&mut self) {
        if self.creation.stage == CreationStage::Configured {
            self.confirm_configured_creation();
            return;
        }
        match self.creation.stage {
            CreationStage::Configured => unreachable!("configured creation handled above"),
            CreationStage::Identity => {
                let name_ok = self.dispatch_creation(CreationCommand::SetName {
                    name: self.creation.draft.name.clone(),
                });
                let name_message = self.creation_message.clone();
                if name_ok {
                    self.creation_log
                        .push("A name settles onto the page.".to_owned());
                }
                let pronouns = ["he/him", "her/she", "they/them"][self.pronoun_selected];
                let pronouns_ok = self.dispatch_creation(CreationCommand::SetPronouns {
                    pronouns: pronouns.to_owned(),
                });
                if !name_ok {
                    self.creation_message = name_message;
                } else if name_ok && pronouns_ok {
                    self.advance_creation();
                }
            }
            CreationStage::Background => {
                let options = self.creation_options();
                let Some(option) = options.get(self.creation_selected).cloned() else {
                    return;
                };
                if self.dispatch_creation(CreationCommand::ChooseBackground {
                    background: option.id,
                }) {
                    self.advance_creation();
                }
            }
            CreationStage::Traits => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    let accepted = if self.creation.draft.traits.contains(&option.id) {
                        self.dispatch_creation(CreationCommand::RemoveTrait {
                            trait_id: option.id,
                        })
                    } else {
                        self.dispatch_creation(CreationCommand::AddTrait {
                            trait_id: option.id,
                        })
                    };
                    if accepted && self.creation.draft.traits.len() == 2 {
                        self.advance_creation();
                    }
                }
            }
            CreationStage::CastingStyle => {
                let styles = [
                    CastingStyle::Willpower,
                    CastingStyle::Technique,
                    CastingStyle::Intellect,
                ];
                if let Some(style) = styles.get(self.creation_selected).copied()
                    && self.dispatch_creation(CreationCommand::ChooseCastingStyle { style })
                {
                    self.advance_creation();
                }
            }
            CreationStage::StudyInterest => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseStudyInterest {
                        interest: option.id,
                    })
                {
                    self.advance_creation();
                }
            }
            CreationStage::MarketArrival => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseAffiliation {
                        affiliation: option.id.clone(),
                    })
                {
                    self.apply_house_theme(&option.id);
                    self.advance_creation();
                }
            }
            CreationStage::EquipmentShop => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    self.dispatch_creation(CreationCommand::ChooseEquipmentPackage {
                        package: option.id,
                    });
                    self.advance_creation();
                }
            }
            CreationStage::CompanionShop => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    if self.creation.inspected_companions.contains(&option.id) {
                        if self.dispatch_creation(CreationCommand::ChooseCompanion {
                            companion: option.id,
                        }) {
                            self.advance_creation();
                        }
                    } else {
                        self.dispatch_creation(CreationCommand::InspectCompanion {
                            companion: option.id,
                        });
                    }
                }
            }
            CreationStage::WandShop => {
                self.ensure_wand_candidates();
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseWand { wand: option.id })
                {
                    self.advance_creation();
                }
            }
            CreationStage::AbilityScores => self.confirm_ability_scores(),
            CreationStage::Review => {
                if self.dispatch_creation(CreationCommand::ConfirmCharacter)
                    && self.creation.stage == CreationStage::Complete
                {
                    let opening_scene = self.engine.state().active_scene.clone();
                    match complete_character(&self.creation, opening_scene) {
                        Ok(outcome) => {
                            let character = outcome.character;
                            let Some(campaign) = self.campaign.as_ref() else {
                                self.creation_message =
                                    Some("The character ruleset could not be resolved.".to_owned());
                                return;
                            };
                            let aggregate = match CharacterAggregate::from_legacy_with_catalog(
                                &character,
                                campaign.ruleset.manifest.id.clone(),
                                campaign.ruleset.fingerprint.clone(),
                                &campaign.ruleset.catalog,
                            ) {
                                Ok(aggregate) => aggregate,
                                Err(error) => {
                                    self.creation_message = Some(error.to_string());
                                    return;
                                }
                            };
                            let events =
                                self.engine
                                    .dispatch_interactive(GameCommand::InstallCharacter {
                                        character: Box::new(character.clone()),
                                    });
                            if events.iter().any(|event| {
                                matches!(event, storyforge_core::GameEvent::CommandRejected { .. })
                            }) {
                                self.creation_message = Some(
                                    "The character could not enter the game state.".to_owned(),
                                );
                            } else {
                                let aggregate_events = self.engine.dispatch_interactive(
                                    GameCommand::InstallCharacterAggregate {
                                        character: Box::new(aggregate),
                                    },
                                );
                                if aggregate_events.iter().any(|event| {
                                    matches!(
                                        event,
                                        storyforge_core::GameEvent::CommandRejected { .. }
                                    )
                                }) {
                                    self.creation_message = Some(
                                        "The generic character aggregate could not be installed."
                                            .to_owned(),
                                    );
                                    return;
                                }
                                self.character = Some(character);
                                if let Err(error) = self.persist_save() {
                                    self.creation_message = Some(error.to_string());
                                } else {
                                    self.screen = Screen::Story;
                                    self.select_focus(Focus::Story);
                                }
                            }
                        }
                        Err(error) => self.creation_message = Some(error.to_string()),
                    }
                }
            }
            CreationStage::Complete => {}
        }
    }

    pub(in crate::app) fn confirm_configured_creation(&mut self) {
        let Some(step) = self.configured_creation_step().cloned() else {
            self.creation_message = Some("The configured creation step is missing.".to_owned());
            return;
        };
        match step.kind {
            CreationStepKind::Category(category_id) => {
                let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                else {
                    return;
                };
                let selected = self
                    .creation
                    .draft
                    .selections
                    .get(&category_id)
                    .is_some_and(|selected| selected.contains(&option.id));
                let command = if selected {
                    CreationCommand::RemoveConfiguredOption {
                        category: category_id.clone(),
                        option: option.id.clone(),
                    }
                } else {
                    CreationCommand::ChooseConfiguredOption {
                        category: category_id.clone(),
                        option: option.id.clone(),
                    }
                };
                if !self.dispatch_creation(command) {
                    return;
                }
                let Some((category_kind, category_maximum)) =
                    self.campaign.as_ref().and_then(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .creation_categories
                            .iter()
                            .find(|category| category.id == category_id)
                            .map(|category| {
                                (
                                    category.kind.clone(),
                                    category.creation_maximum.unwrap_or(category.maximum),
                                )
                            })
                    })
                else {
                    return;
                };
                if category_kind == CharacterChoiceKind::House && !selected {
                    self.apply_house_theme(&option.id);
                }
                let count = self
                    .creation
                    .draft
                    .selections
                    .get(&category_id)
                    .map_or(0, Vec::len);
                if !selected && count == usize::from(category_maximum) {
                    self.advance_creation();
                }
            }
            CreationStepKind::Identity => {
                let name_ok = self.dispatch_creation(CreationCommand::SetName {
                    name: self.creation.draft.name.clone(),
                });
                let name_message = self.creation_message.clone();
                let pronouns = ["he/him", "she/her", "they/them"][self.pronoun_selected];
                let pronouns_ok = self.dispatch_creation(CreationCommand::SetPronouns {
                    pronouns: pronouns.to_owned(),
                });
                if !name_ok {
                    self.creation_message = name_message;
                } else if pronouns_ok {
                    self.advance_creation();
                }
            }
            CreationStepKind::AbilityScores => self.confirm_ability_scores(),
            CreationStepKind::AbilityAdjustments => {
                let Some(source) = self.active_ability_adjustment_source() else {
                    self.advance_creation();
                    return;
                };
                let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                else {
                    return;
                };
                if self.dispatch_creation(CreationCommand::ChooseAbilityAdjustment {
                    source,
                    ability: option.id,
                }) && self.active_ability_adjustment_source().is_none()
                {
                    self.advance_creation();
                }
            }
            CreationStepKind::Review => self.confirm_configured_character(),
        }
    }

    pub(in crate::app) fn confirm_configured_character(&mut self) {
        if !self.dispatch_creation(CreationCommand::ConfirmCharacter)
            || self.creation.stage != CreationStage::Complete
        {
            return;
        }
        let opening_scene = self.engine.state().active_scene.clone();
        let Some(campaign) = self.campaign.as_ref() else {
            self.creation_message = Some("The character ruleset could not be resolved.".to_owned());
            return;
        };
        let outcome = match complete_configured_character(
            &self.creation,
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
            &campaign.ruleset.catalog,
            &campaign.ruleset.manifest.capabilities,
            opening_scene,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.creation_message = Some(error.to_string());
                return;
            }
        };
        let character = outcome.character;
        let events = self
            .engine
            .dispatch_interactive(GameCommand::InstallCharacter {
                character: Box::new(character.clone()),
            });
        if events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            self.creation_message =
                Some("The character could not enter the game state.".to_owned());
            return;
        }
        let aggregate_events =
            self.engine
                .dispatch_interactive(GameCommand::InstallCharacterAggregate {
                    character: Box::new(outcome.aggregate),
                });
        if aggregate_events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            self.creation_message =
                Some("The generic character aggregate could not be installed.".to_owned());
            return;
        }
        self.character = Some(character);
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        } else {
            self.screen = Screen::Story;
            self.select_focus(Focus::Story);
        }
    }
}
