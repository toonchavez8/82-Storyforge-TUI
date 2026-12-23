//! Character creation choices and confirmation.

use super::{
    AbilityAdjustmentGrant, AbilityGenerationMethod, AbilityScores, App, CastingStyle,
    CharacterAggregate, CharacterChoiceKind, ContentId, CreationCatalogIds, CreationCommand,
    CreationEvent, CreationOptionDefinition, CreationShopKind, CreationStage,
    CreationStepDefinition, CreationStepKind, Focus, GameCommand, GameEvent, Screen, Theme,
    ThemeId, ability_adjustment_grants, apply_creation_events, complete_character,
    complete_configured_character, creation_option_prerequisites_match,
    creation_stage_uses_actions, creation_step_is_available, handle_creation_command_with_catalog,
};

impl App {
    /// Returns the selectable data for the active creation stage.
    ///
    /// The catalog is campaign content. A campaign-less app deliberately exposes
    /// no choices, which keeps unit tests free from filesystem fixtures.
    pub(crate) fn creation_options(&self) -> Vec<CreationOptionDefinition> {
        if self.creation.stage == CreationStage::Configured {
            let Some(campaign) = self.campaign.as_ref() else {
                return Vec::new();
            };
            if self.creation_step_is(CreationStepKind::AbilityAdjustments) {
                let allowed = self.allowed_ability_adjustments();
                return campaign
                    .ruleset
                    .catalog
                    .abilities
                    .iter()
                    .filter(|ability| allowed.is_empty() || allowed.contains(&ability.id))
                    .map(|ability| CreationOptionDefinition {
                        id: ability.id.clone(),
                        title: ability.title.clone(),
                        description: format!(
                            "Assign a pack-granted increase to {}.",
                            ability.title
                        ),
                        details: Vec::new(),
                    })
                    .collect();
            }
            let Some(CreationStepKind::Category(category_id)) =
                self.configured_creation_step().map(|step| &step.kind)
            else {
                return Vec::new();
            };
            let Some(category) = campaign
                .ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| &category.id == category_id)
            else {
                return Vec::new();
            };
            return category
                .options
                .iter()
                .filter_map(|id| {
                    campaign
                        .ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| &option.id == id)
                        .filter(|option| {
                            creation_option_prerequisites_match(
                                &self.creation,
                                option,
                                &campaign.ruleset.catalog.options,
                                &campaign.ruleset.catalog.features,
                            )
                        })
                        .map(|option| CreationOptionDefinition {
                            id: option.id.clone(),
                            title: option.title.clone(),
                            description: option.description.clone(),
                            details: option.details.clone(),
                        })
                })
                .collect();
        }
        if let Some(options) = self.ruleset_creation_options() {
            return options;
        }
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return Vec::new();
        };
        match self.creation.stage {
            CreationStage::Background => catalog.backgrounds.clone(),
            CreationStage::Traits => catalog.traits.clone(),
            CreationStage::CastingStyle => catalog.casting_styles.clone(),
            CreationStage::StudyInterest => catalog.study_interests.clone(),
            CreationStage::MarketArrival => catalog.affiliations.clone(),
            CreationStage::EquipmentShop => {
                self.options_for_shop(&catalog.equipment_packages, CreationShopKind::Equipment)
            }
            CreationStage::CompanionShop => {
                self.options_for_shop(&catalog.companions, CreationShopKind::Companion)
            }
            CreationStage::WandShop => {
                let options = self.options_for_shop(&catalog.wands, CreationShopKind::Wand);
                if self.creation.wand_candidates.is_empty() {
                    options
                } else {
                    options
                        .iter()
                        .filter(|wand| self.creation.wand_candidates.contains(&wand.id))
                        .cloned()
                        .collect()
                }
            }
            CreationStage::AbilityScores
            | CreationStage::Identity
            | CreationStage::Review
            | CreationStage::Complete
            | CreationStage::Configured => Vec::new(),
        }
    }

    pub(in crate::app) fn allowed_ability_adjustments(&self) -> Vec<storyforge_core::ContentId> {
        let source = self.active_ability_adjustment_source();
        self.ability_adjustment_grants()
            .into_iter()
            .find(|grant| Some(&grant.source) == source.as_ref())
            .map(|grant| grant.allowed_abilities)
            .unwrap_or_default()
    }

    pub(in crate::app) fn ruleset_creation_options(&self) -> Option<Vec<CreationOptionDefinition>> {
        let campaign = self.campaign.as_ref()?;
        let kind = match self.creation.stage {
            CreationStage::Background if campaign.creation.backgrounds.is_empty() => {
                CharacterChoiceKind::Background
            }
            CreationStage::Traits if campaign.creation.traits.is_empty() => {
                CharacterChoiceKind::Feat
            }
            CreationStage::CastingStyle if campaign.creation.casting_styles.is_empty() => {
                CharacterChoiceKind::Class
            }
            CreationStage::StudyInterest if campaign.creation.study_interests.is_empty() => {
                CharacterChoiceKind::Subclass
            }
            CreationStage::MarketArrival if campaign.creation.affiliations.is_empty() => {
                CharacterChoiceKind::House
            }
            CreationStage::CompanionShop if campaign.creation.companions.is_empty() => {
                CharacterChoiceKind::Familiar
            }
            CreationStage::WandShop if campaign.creation.wands.is_empty() => {
                CharacterChoiceKind::Wand
            }
            _ => return None,
        };
        let category = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == kind)?;
        let mut options = category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id)
                    .map(|option| CreationOptionDefinition {
                        id: option.id.clone(),
                        title: option.title.clone(),
                        description: option.description.clone(),
                        details: option.details.clone(),
                    })
            })
            .collect::<Vec<_>>();
        if matches!(
            kind,
            CharacterChoiceKind::Familiar | CharacterChoiceKind::Wand
        ) && let Some(inventory) = self.shop_inventory(match kind {
            CharacterChoiceKind::Familiar => CreationShopKind::Companion,
            CharacterChoiceKind::Wand => CreationShopKind::Wand,
            _ => unreachable!(),
        }) {
            options.retain(|option| inventory.contains(&option.id));
        }
        if kind == CharacterChoiceKind::Wand && !self.creation.wand_candidates.is_empty() {
            options.retain(|option| self.creation.wand_candidates.contains(&option.id));
        }
        (!options.is_empty()).then_some(options)
    }

    /// Returns the active pack-defined creation step.
    pub(crate) fn configured_creation_step(&self) -> Option<&CreationStepDefinition> {
        if self.creation.stage != CreationStage::Configured {
            return None;
        }
        let campaign = self.campaign.as_ref()?;
        let step = campaign
            .ruleset
            .catalog
            .creation_steps
            .get(self.creation.configured_step)?;
        creation_step_is_available(
            &self.creation,
            step,
            &campaign.ruleset.catalog.options,
            &campaign.ruleset.catalog.features,
        )
        .then_some(step)
    }

    /// Returns whether the active legacy or configured step has this behavior.
    pub(crate) fn creation_step_is(&self, kind: CreationStepKind) -> bool {
        if self.creation.stage == CreationStage::Configured {
            return self
                .configured_creation_step()
                .is_some_and(|step| step.kind == kind);
        }
        matches!(
            (self.creation.stage, kind),
            (CreationStage::Identity, CreationStepKind::Identity)
                | (
                    CreationStage::AbilityScores,
                    CreationStepKind::AbilityScores
                )
                | (CreationStage::Review, CreationStepKind::Review)
        )
    }

    /// Returns the pack-defined flexible ability increases active in the draft.
    pub(crate) fn ability_adjustment_grants(&self) -> Vec<AbilityAdjustmentGrant> {
        self.campaign.as_ref().map_or_else(Vec::new, |campaign| {
            ability_adjustment_grants(&self.creation.draft.selections, &campaign.ruleset.catalog)
        })
    }

    /// Returns the first grant that still needs an ability assignment.
    pub(crate) fn active_ability_adjustment_source(&self) -> Option<ContentId> {
        self.ability_adjustment_grants()
            .into_iter()
            .find(|grant| {
                self.creation
                    .draft
                    .ability_adjustments
                    .get(&grant.source)
                    .map_or(0, Vec::len)
                    < usize::from(grant.count)
            })
            .map(|grant| grant.source)
    }

    /// Filters a creation catalog section through the active market inventory.
    pub(in crate::app) fn options_for_shop(
        &self,
        options: &[CreationOptionDefinition],
        kind: CreationShopKind,
    ) -> Vec<CreationOptionDefinition> {
        let Some(inventory) = self.shop_inventory(kind) else {
            return options.to_vec();
        };
        options
            .iter()
            .filter(|option| inventory.contains(&option.id))
            .cloned()
            .collect()
    }

    /// Returns the first market's inventory for a typed shop kind.
    pub(in crate::app) fn shop_inventory(&self, kind: CreationShopKind) -> Option<Vec<ContentId>> {
        self.campaign
            .as_ref()?
            .markets
            .first()?
            .shops
            .iter()
            .find(|shop| shop.kind == kind)
            .map(|shop| shop.inventory.clone())
    }

    /// Applies the bundled house palette after a pack-backed House selection.
    pub(in crate::app) fn apply_house_theme(&mut self, id: &ContentId) {
        let theme_id = match id.as_str() {
            "ww.house.gryffindor" => ThemeId::Lion,
            "ww.house.ravenclaw" => ThemeId::Raven,
            "ww.house.hufflepuff" => ThemeId::Badger,
            "ww.house.slytherin" => ThemeId::Serpent,
            _ => return,
        };
        self.theme_id = theme_id;
        self.theme = Theme::for_id(theme_id);
    }

    /// Builds the catalog membership view consumed by core validation.
    pub(in crate::app) fn creation_catalog_ids(&self) -> CreationCatalogIds {
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return CreationCatalogIds::default();
        };
        let mut ids = CreationCatalogIds {
            backgrounds: catalog
                .backgrounds
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            traits: catalog
                .traits
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            casting_styles: catalog
                .casting_styles
                .iter()
                .enumerate()
                .filter_map(|(index, _)| {
                    [
                        CastingStyle::Willpower,
                        CastingStyle::Technique,
                        CastingStyle::Intellect,
                    ]
                    .get(index)
                    .copied()
                })
                .collect(),
            study_interests: catalog
                .study_interests
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            affiliations: catalog
                .affiliations
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            equipment_packages: self
                .options_for_shop(&catalog.equipment_packages, CreationShopKind::Equipment)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            companions: self
                .options_for_shop(&catalog.companions, CreationShopKind::Companion)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            wands: self
                .options_for_shop(&catalog.wands, CreationShopKind::Wand)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
        };
        if let Some(campaign) = self.campaign.as_ref() {
            for category in &campaign.ruleset.catalog.creation_categories {
                for option_id in &category.options {
                    match category.kind {
                        CharacterChoiceKind::Background => ids.backgrounds.push(option_id.clone()),
                        CharacterChoiceKind::Feat => ids.traits.push(option_id.clone()),
                        CharacterChoiceKind::Class => {
                            let title = campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == option_id)
                                .map_or("", |option| option.title.as_str());
                            if let Some(style) = [
                                ("Willpower", CastingStyle::Willpower),
                                ("Technique", CastingStyle::Technique),
                                ("Intellect", CastingStyle::Intellect),
                            ]
                            .iter()
                            .find(|(candidate, _)| title.eq_ignore_ascii_case(candidate))
                            .map(|(_, style)| *style)
                            {
                                ids.casting_styles.push(style);
                            }
                        }
                        CharacterChoiceKind::Subclass => {
                            ids.study_interests.push(option_id.clone());
                        }
                        CharacterChoiceKind::House => ids.affiliations.push(option_id.clone()),
                        CharacterChoiceKind::Familiar => ids.companions.push(option_id.clone()),
                        CharacterChoiceKind::Wand => ids.wands.push(option_id.clone()),
                        _ => {}
                    }
                }
            }
        }
        ids
    }

    /// Resolves a creation ID to its campaign-facing display title.
    pub(crate) fn creation_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .into_iter()
            .flat_map(|campaign| {
                [
                    &campaign.creation.backgrounds,
                    &campaign.creation.traits,
                    &campaign.creation.casting_styles,
                    &campaign.creation.study_interests,
                    &campaign.creation.affiliations,
                    &campaign.creation.equipment_packages,
                    &campaign.creation.companions,
                    &campaign.creation.wands,
                ]
            })
            .flatten()
            .find(|option| &option.id == id)
            .map_or_else(
                || {
                    self.campaign
                        .as_ref()
                        .and_then(|campaign| {
                            campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == id)
                        })
                        .map_or_else(|| id.to_string(), |option| option.title.clone())
                },
                |option| option.title.clone(),
            )
    }

    /// Resolves a creation ID to its campaign-facing mechanical or narrative detail.
    pub(crate) fn creation_description(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .into_iter()
            .flat_map(|campaign| {
                [
                    &campaign.creation.backgrounds,
                    &campaign.creation.traits,
                    &campaign.creation.casting_styles,
                    &campaign.creation.study_interests,
                    &campaign.creation.affiliations,
                    &campaign.creation.equipment_packages,
                    &campaign.creation.companions,
                    &campaign.creation.wands,
                ]
            })
            .flatten()
            .find(|option| &option.id == id)
            .map_or_else(
                || {
                    self.campaign
                        .as_ref()
                        .and_then(|campaign| {
                            campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == id)
                        })
                        .map_or_else(String::new, |option| option.description.clone())
                },
                |option| option.description.clone(),
            )
    }

    /// Turns accepted creation events into compact narrative progress notes.
    pub(in crate::app) fn creation_event_line(event: &CreationEvent) -> Option<&'static str> {
        match event {
            CreationEvent::ConfiguredOptionSelected { .. } => Some("A choice is recorded."),
            CreationEvent::ConfiguredOptionRemoved { .. } => Some("A choice is reconsidered."),
            CreationEvent::PronounsSet { .. } => Some("Your identity is clear."),
            CreationEvent::BackgroundChosen { .. } => Some("You choose where your story began."),
            CreationEvent::TraitAdded { .. } => Some("A trait takes shape."),
            CreationEvent::TraitRemoved { .. } => Some("You reconsider one part of yourself."),
            CreationEvent::CastingStyleChosen { .. } => Some("You find a way to cast."),
            CreationEvent::StudyInterestChosen { .. } => Some("A subject catches your attention."),
            CreationEvent::AffiliationChosen { .. } => {
                Some("You find a first circle at the academy.")
            }
            CreationEvent::EquipmentPackageChosen { .. } => {
                Some("Lantern Row sends you on with supplies.")
            }
            CreationEvent::CompanionInspected { .. } => {
                Some("You take time to meet a possible companion.")
            }
            CreationEvent::CompanionChosen { .. } => Some("A companion chooses to come along."),
            CreationEvent::WandCandidatesRegistered { .. } => {
                Some("The wand trial offers a small set of candidates.")
            }
            CreationEvent::WandChosen { .. } => Some("One wand answers your hand."),
            CreationEvent::AbilityMethodChosen { .. } => {
                Some("Your method for shaping ability is set.")
            }
            CreationEvent::AbilityScoresRolled { .. } => Some("Six scores tumble onto the table."),
            CreationEvent::AbilityScoresConfirmed { .. } => {
                Some("Your abilities are ready for the academy.")
            }
            CreationEvent::AbilityAdjustmentChosen { .. } => {
                Some("An ability grows into its new shape.")
            }
            CreationEvent::AbilityAdjustmentRemoved { .. } => {
                Some("You reconsider where an ability increase belongs.")
            }
            CreationEvent::ConfiguredStepChanged { .. }
            | CreationEvent::DiceRolled { .. }
            | CreationEvent::RolledScoreAssigned { .. }
            | CreationEvent::PointBuyAdjusted { .. }
            | CreationEvent::AbilityScoreRerolled { .. }
            | CreationEvent::StageReverted { .. }
            | CreationEvent::CreationConfirmed
            | CreationEvent::CreationRejected { .. }
            | CreationEvent::AgeSet { .. }
            | CreationEvent::NameSet { .. }
            | CreationEvent::NameCleared => None,
            CreationEvent::StageAdvanced { stage } => match stage {
                CreationStage::Background => Some("The first choices are waiting."),
                CreationStage::Traits => Some("Now choose the traits you carry with you."),
                CreationStage::CastingStyle => Some("Find your approach to magic."),
                CreationStage::StudyInterest => Some("Choose what you will study at the academy."),
                CreationStage::MarketArrival => Some("Lantern Row opens its lamps."),
                CreationStage::EquipmentShop => Some("The shops have their doors open."),
                CreationStage::CompanionShop => Some("Something living is waiting to meet you."),
                CreationStage::WandShop => {
                    Some("The quiet bough keeps its best drawers for this moment.")
                }
                CreationStage::AbilityScores => Some("Now shape the abilities you will carry."),
                CreationStage::Review => Some("Your choices are gathered for review."),
                CreationStage::Complete => Some("The academy has a place for you."),
                CreationStage::Configured | CreationStage::Identity => None,
            },
            CreationEvent::CharacterCreated => {
                Some("Your character is ready. The opening scene begins.")
            }
        }
    }

    /// Records command events, applies them, and preserves rejection text for the UI.
    #[allow(clippy::needless_pass_by_value)]
    pub(in crate::app) fn dispatch_creation(&mut self, command: CreationCommand) -> bool {
        let catalog = self.creation_catalog_ids();
        let events = handle_creation_command_with_catalog(
            &self.creation,
            &command,
            catalog.as_core(
                self.campaign
                    .as_ref()
                    .map(|campaign| &campaign.ruleset.catalog),
            ),
        );
        self.record_creation_rolls(&events);
        self.creation_message = events.iter().find_map(|event| match event {
            CreationEvent::CreationRejected { reason } => Some(reason.clone()),
            _ => None,
        });
        let accepted = self.creation_message.is_none();
        apply_creation_events(&mut self.creation, &events);
        self.creation_log.extend(
            events
                .iter()
                .filter_map(Self::creation_event_line)
                .map(str::to_owned),
        );
        accepted
    }

    /// Sends every creation dice event to the shared tray before applying the result.
    pub(in crate::app) fn record_creation_rolls(&mut self, events: &[CreationEvent]) {
        for event in events {
            if let CreationEvent::DiceRolled { roll } = event {
                self.dice_tray.record((**roll).clone());
            }
        }
    }

    /// Advances to the next stage after a completed selection and resets its cursor.
    pub(in crate::app) fn advance_creation(&mut self) {
        if self.dispatch_creation(CreationCommand::AdvanceStage) {
            self.creation_selected = 0;
            if self.creation_step_uses_actions() {
                self.select_focus(Focus::Actions);
            }
        }
    }

    pub(in crate::app) fn creation_step_uses_actions(&self) -> bool {
        if self.creation.stage == CreationStage::Configured {
            return self.configured_creation_step().is_some_and(|step| {
                matches!(
                    step.kind,
                    CreationStepKind::Category(_)
                        | CreationStepKind::AbilityScores
                        | CreationStepKind::AbilityAdjustments
                )
            });
        }
        creation_stage_uses_actions(self.creation.stage)
    }

    /// Generates a stable three-wand trial only when the saved draft has none.
    pub(in crate::app) fn ensure_wand_candidates(&mut self) {
        if self.creation.stage != CreationStage::WandShop {
            return;
        }
        if !self.creation.wand_candidates.is_empty() {
            return;
        }
        // Resolve the visible options through the same campaign/ruleset path as
        // the wand screen. Campaigns may intentionally leave this section empty
        // when their selected ruleset owns the wand definitions.
        let options = self.creation_options();
        let count = options.len().min(3);
        if count == 0 {
            return;
        }
        let start =
            usize::try_from(self.creation.candidate_seed % options.len() as u64).unwrap_or(0);
        let candidates = (0..count)
            .map(|offset| options[(start + offset) % options.len()].id.clone())
            .collect();
        self.dispatch_creation(CreationCommand::RegisterWandCandidates { candidates });
    }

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
                            .map(|category| (category.kind.clone(), category.maximum))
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

    /// Moves a creation-list cursor while keeping it within its current data set.
    pub(in crate::app) fn move_creation_selection(&mut self, direction: isize) {
        self.ensure_wand_candidates();
        let count = self.creation_action_count();
        if count == 0 {
            return;
        }
        self.creation_selected = self
            .creation_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Returns the number of controls in the current creation action list.
    pub(in crate::app) fn creation_action_count(&self) -> usize {
        if self.creation_step_is(CreationStepKind::AbilityScores) {
            if self.creation.draft.ability_generation.is_none() {
                2
            } else if self.creation.draft.ability_scores.is_some() {
                1 + usize::from(self.next_ability_method().is_some())
            } else {
                7 + usize::from(self.next_ability_method().is_some())
            }
        } else {
            self.creation_options().len()
        }
    }

    /// Returns the next allowed method in the alternating four-attempt route.
    pub(crate) fn next_ability_method(&self) -> Option<AbilityGenerationMethod> {
        let current = self.creation.draft.ability_generation?;
        if self.creation.ability_method_history.len() >= 4 {
            return None;
        }
        let next = match current {
            AbilityGenerationMethod::DigitalRoll => AbilityGenerationMethod::PointBuy,
            AbilityGenerationMethod::PointBuy => AbilityGenerationMethod::DigitalRoll,
        };
        (self
            .creation
            .ability_method_history
            .iter()
            .filter(|visited| **visited == next)
            .count()
            < 2)
        .then_some(next)
    }

    /// Chooses a method and rolls immediately when entering a digital attempt.
    pub(in crate::app) fn choose_ability_method(&mut self, method: AbilityGenerationMethod) {
        if self.dispatch_creation(CreationCommand::ChooseAbilityMethod { method })
            && method == AbilityGenerationMethod::DigitalRoll
        {
            self.dispatch_creation(CreationCommand::RollAbilityScores);
            self.ability_pool_selected = 0;
        }
        self.creation_selected = 0;
    }

    /// Applies the controls for the ability-score stage.
    pub(in crate::app) fn confirm_ability_scores(&mut self) {
        let abilities = AbilityScores::abilities();
        if self.creation.draft.ability_generation.is_none() {
            let method = match self.creation_selected {
                0 => AbilityGenerationMethod::DigitalRoll,
                1 => AbilityGenerationMethod::PointBuy,
                _ => return,
            };
            self.choose_ability_method(method);
            return;
        }

        if self.creation.draft.ability_scores.is_some() {
            if self.creation_selected == 0 {
                self.advance_creation();
            } else if self.creation_selected == 1
                && let Some(method) = self.next_ability_method()
            {
                self.choose_ability_method(method);
            }
            return;
        }

        if self.creation_selected == abilities.len() {
            if self.dispatch_creation(CreationCommand::ConfirmAbilityScores) {
                self.creation_selected = 0;
            }
            return;
        }

        if self.creation_selected == abilities.len() + 1 {
            if let Some(method) = self.next_ability_method() {
                self.choose_ability_method(method);
            }
            return;
        }

        let Some(ability) = abilities.get(self.creation_selected).copied() else {
            return;
        };
        if self.creation.draft.ability_generation == Some(AbilityGenerationMethod::DigitalRoll) {
            self.dispatch_creation(CreationCommand::AssignRolledScore {
                ability,
                roll_index: self.ability_pool_selected,
            });
        } else {
            self.creation_message = Some("Use left/right to adjust this score.".to_owned());
        }
    }
}
