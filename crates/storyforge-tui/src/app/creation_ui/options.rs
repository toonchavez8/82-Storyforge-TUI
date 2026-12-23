//! Resolve creation options and their catalog descriptions.

use super::super::{
    AbilityAdjustmentGrant, App, CastingStyle, CharacterChoiceKind, ContentId, CreationCatalogIds,
    CreationOptionDefinition, CreationShopKind, CreationStage, CreationStepDefinition,
    CreationStepKind, Theme, ThemeId, ability_adjustment_grants,
    creation_option_prerequisites_match, creation_step_is_available,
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
}
