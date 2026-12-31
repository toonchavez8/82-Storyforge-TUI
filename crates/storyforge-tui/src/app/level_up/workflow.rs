//! Level-up draft validation and class progression.

use super::super::{
    App, CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, ClassMagicProfile,
    ClassMagicProgression, ContentId, Focus, LevelUpChoiceGrant, LevelUpSelection, LoadedCampaign,
    RulesetCatalog, Screen, apply_option,
};

/// The active level-up section shown in the selection screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelUpMode {
    /// Choose which existing class gains a level.
    Class,
    /// Select newly granted cantrips.
    Cantrips,
    /// Select newly granted leveled spells.
    Spells,
    /// Exchange previously known leveled spells.
    Replacements,
    /// Select newly granted Metamagic options.
    Metamagic,
    /// Select options from one ruleset-defined class progression category.
    FeatureChoices(usize),
    /// Review staged picks and apply the class level.
    Review,
}

/// Transient choices for a level-up, kept out of the save until confirmed.
#[derive(Debug, Clone)]
pub(crate) struct LevelUpWorkflow {
    /// Existing classes with a next progression row.
    pub(crate) class_options: Vec<ContentId>,
    /// The casting class whose next progression row is being applied.
    pub(crate) class_id: ContentId,
    /// Class level before the pending level.
    pub(crate) previous_level: u8,
    /// Class level after the pending level.
    pub(crate) next_level: u8,
    /// Hit die available on Review for this class, when the pack configures HP gains.
    pub(crate) hit_die: Option<u8>,
    /// Number of new cantrips required by the next progression row.
    pub(crate) cantrips_required: usize,
    /// Number of new leveled spells required by the next progression row.
    pub(crate) spells_required: usize,
    /// Maximum number of optional replacements allowed by the row.
    pub(crate) replacements_allowed: usize,
    /// Number of new Metamagic options required by the next progression row.
    pub(crate) metamagic_required: usize,
    /// Choice categories offered by the next class progression row.
    pub(crate) feature_choices: Vec<LevelUpChoiceGrant>,
    /// Highest spell level currently supported by the next row's slots.
    pub(crate) maximum_spell_level: u8,
    /// The spell choices staged for the core level-up command.
    pub(crate) selection: LevelUpSelection,
    /// Current section of the chooser.
    pub(crate) mode: LevelUpMode,
    /// Candidate cursor for the active section.
    pub(crate) selected: usize,
    /// Previously known spell awaiting its replacement choice.
    pub(crate) pending_replacement_source: Option<ContentId>,
    /// Feedback about an incomplete selection or rejected command.
    pub(crate) message: Option<String>,
}

type StagedFeatureChoices = (
    Vec<LevelUpChoiceGrant>,
    std::collections::BTreeMap<ContentId, Vec<ContentId>>,
);

pub(super) fn option_matches_spell_level(
    option: &CharacterOptionDefinition,
    grant: &LevelUpChoiceGrant,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> bool {
    grant.spell_level.is_none_or(|spell_level| {
        character.spellcasting.known_spells.contains(&option.id)
            && catalog
                .spells
                .iter()
                .any(|spell| spell.id == option.id && spell.level == spell_level)
    })
}

impl App {
    /// Opens a level-up draft after checking the active class progression.
    pub(in crate::app) fn open_level_up(&mut self) {
        self.level_up = None;
        self.level_up_message = None;
        self.screen = Screen::LevelUp;
        self.select_focus(Focus::Actions);
        match self.create_level_up_workflow(None) {
            Ok(workflow) => self.level_up = Some(workflow),
            Err(reason) => self.level_up_message = Some(reason),
        }
    }

    pub(in crate::app) fn level_up_class_options(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
    ) -> std::result::Result<Vec<ContentId>, String> {
        campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .map_err(|error| error.to_string())?;
        let mut options: Vec<_> = character
            .classes
            .iter()
            .filter(|class| {
                campaign
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .any(|profile| {
                        profile.class_id == class.class_id
                            && class.level.checked_add(1).is_some_and(|next| {
                                profile.progression_at(class.level).is_some()
                                    && profile.progression_at(next).is_some()
                            })
                    })
            })
            .map(|class| class.class_id.clone())
            .collect();
        for entry in &campaign.ruleset.catalog.multiclass_entries {
            if campaign
                .ruleset
                .catalog
                .prepare_multiclass_entry(character, &entry.class_id)
                .is_ok()
            {
                options.push(entry.class_id.clone());
            }
        }
        Ok(options)
    }

    pub(in crate::app) fn level_up_required_choices(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
        profile: &ClassMagicProfile,
        previous: &ClassMagicProgression,
        next: &ClassMagicProgression,
    ) -> std::result::Result<(u8, u8, u8), String> {
        if profile.has_spellcasting() {
            Self::validate_known_spell_totals(character, campaign, previous)?;
        }
        let cantrips = next
            .cantrips_known
            .checked_sub(previous.cantrips_known)
            .ok_or_else(|| "Cantrip progression cannot decrease.".to_owned())?;
        let spells = next
            .spells_known
            .checked_sub(previous.spells_known)
            .ok_or_else(|| "Known-spell progression cannot decrease.".to_owned())?;
        let metamagic = next
            .metamagic_options
            .checked_sub(previous.metamagic_options)
            .ok_or_else(|| "Metamagic progression cannot decrease.".to_owned())?;
        Self::validate_known_metamagic_options(character, campaign, profile, previous)?;
        if metamagic > 0 {
            Self::validate_metamagic_choice_category(campaign, profile, next)?;
        }
        Ok((cantrips, spells, metamagic))
    }

    pub(in crate::app) fn validate_level_up_total(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
    ) -> std::result::Result<(), String> {
        let capabilities = &campaign.ruleset.manifest.capabilities;
        if character.classes.len() > 1 && !capabilities.multiclass {
            return Err("This ruleset does not allow multiclass characters.".to_owned());
        }
        let next_total_level = character
            .total_level()
            .checked_add(1)
            .ok_or_else(|| "Character level cannot exceed 255.".to_owned())?;
        if next_total_level > capabilities.maximum_level {
            return Err("The character has reached the ruleset's maximum level.".to_owned());
        }
        campaign
            .ruleset
            .catalog
            .experience
            .validate_level_up(character.experience, next_total_level)
    }

    pub(in crate::app) fn create_level_up_workflow(
        &self,
        selected_class: Option<&ContentId>,
    ) -> std::result::Result<LevelUpWorkflow, String> {
        let campaign = self
            .campaign
            .as_ref()
            .ok_or_else(|| "Load a ruleset campaign before leveling up.".to_owned())?;
        let character = self.engine.state().character.as_ref().ok_or_else(|| {
            "Level-up requires a ruleset-aware character. Complete character creation first."
                .to_owned()
        })?;
        Self::validate_level_up_total(character, campaign)?;
        let class_options = Self::level_up_class_options(character, campaign)?;
        let class_id = class_options
            .iter()
            .find(|id| selected_class.is_none_or(|selected| *id == selected))
            .cloned()
            .ok_or_else(|| "No selected class has a next progression row.".to_owned())?;
        let class = character
            .classes
            .iter()
            .find(|class| class.class_id == class_id);
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class_id)
            .ok_or_else(|| "The selected class has no progression.".to_owned())?;
        let empty_row = ClassMagicProgression::default();
        let (previous_row, next_row, next_level) = if let Some(class) = class {
            Self::next_level_progression(profile, &class.class_id, class.level)?
        } else {
            let row = profile
                .progression_at(1)
                .ok_or_else(|| "The selected class has no first-level progression.".to_owned())?;
            (&empty_row, row, 1)
        };
        let (cantrips_required, spells_required, metamagic_required) =
            Self::level_up_required_choices(character, campaign, profile, previous_row, next_row)?;
        let maximum_spell_level = next_row
            .slot_maxima
            .iter()
            .rposition(|maximum| *maximum > 0)
            .and_then(|index| u8::try_from(index + 1).ok())
            .unwrap_or(0)
            .min(profile.maximum_spell_level);
        let mut next_level_character = Self::level_up_candidate_character(
            character,
            &campaign.ruleset.catalog,
            &class_id,
            next_level,
        )?;
        let (feature_choices, staged_feature_choices) = Self::stage_level_up_feature_choices(
            &mut next_level_character,
            &next_row.feature_choices,
            &campaign.ruleset.catalog,
        )?;
        let mut workflow = LevelUpWorkflow {
            class_options,
            class_id: class_id.clone(),
            previous_level: class.map_or(0, |class| class.level),
            next_level,
            hit_die: campaign.ruleset.catalog.level_up_hit_die(&class_id),
            cantrips_required: usize::from(cantrips_required),
            spells_required: usize::from(spells_required),
            replacements_allowed: usize::from(next_row.spell_replacements_on_level_up),
            metamagic_required: usize::from(metamagic_required),
            feature_choices,
            maximum_spell_level,
            selection: LevelUpSelection {
                class_id: class_id.clone(),
                roll_hit_points: false,
                new_cantrips: Vec::new(),
                new_spells: Vec::new(),
                replacements: Vec::new(),
                new_metamagic: Vec::new(),
                new_feature_choices: staged_feature_choices,
            },
            mode: LevelUpMode::Review,
            selected: 0,
            pending_replacement_source: None,
            message: None,
        };
        workflow.mode = Self::level_up_modes_for(&workflow)[0];
        if workflow.mode == LevelUpMode::Class {
            workflow.selected = workflow
                .class_options
                .iter()
                .position(|id| id == &workflow.class_id)
                .unwrap_or(0);
        }
        Ok(workflow)
    }

    pub(in crate::app) fn validate_metamagic_choice_category(
        campaign: &LoadedCampaign,
        profile: &ClassMagicProfile,
        next_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let category_id = profile.metamagic_category.as_ref().ok_or_else(|| {
            format!(
                "Class `{}` has no Metamagic option category.",
                profile.class_id
            )
        })?;
        let category = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| &category.id == category_id)
            .ok_or_else(|| format!("Metamagic category `{category_id}` is missing."))?;
        let option_count = category
            .options
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if category.kind != CharacterChoiceKind::Metamagic
            || option_count < usize::from(next_row.metamagic_options)
        {
            return Err(format!(
                "Metamagic category `{category_id}` does not have enough distinct choices."
            ));
        }
        Ok(())
    }

    pub(in crate::app) fn stage_level_up_feature_choices(
        character: &mut CharacterAggregate,
        grants: &[LevelUpChoiceGrant],
        catalog: &RulesetCatalog,
    ) -> std::result::Result<StagedFeatureChoices, String> {
        let mut feature_choices = Vec::new();
        let mut staged_feature_choices = std::collections::BTreeMap::new();
        for grant in grants {
            if !grant
                .prerequisites
                .iter()
                .all(|prerequisite| character.satisfies(prerequisite))
            {
                continue;
            }
            let category = catalog
                .creation_categories
                .iter()
                .find(|category| category.id == grant.category)
                .ok_or_else(|| {
                    format!("feature-choice category `{}` is missing.", grant.category)
                })?;
            let known = character
                .selections
                .get(&grant.category)
                .map_or(&[][..], Vec::as_slice);
            let eligible = category
                .options
                .iter()
                .filter_map(|id| {
                    catalog
                        .options
                        .iter()
                        .find(|option| option.id == *id && option.category == grant.category)
                })
                .filter(|option| {
                    !known.contains(&option.id)
                        && option_matches_spell_level(option, grant, character, catalog)
                        && option
                            .prerequisites
                            .iter()
                            .all(|prerequisite| character.satisfies(prerequisite))
                })
                .map(|option| option.id.clone())
                .collect::<Vec<_>>();
            if grant.minimum == grant.maximum && eligible.len() == usize::from(grant.minimum) {
                for option_id in &eligible {
                    let option = catalog
                        .options
                        .iter()
                        .find(|option| option.id == *option_id && option.category == grant.category)
                        .ok_or_else(|| format!("feature choice `{option_id}` is missing."))?;
                    apply_option(character, option, catalog).map_err(|error| error.to_string())?;
                }
                staged_feature_choices.insert(grant.category.clone(), eligible);
            }
            feature_choices.push(grant.clone());
        }
        Ok((feature_choices, staged_feature_choices))
    }

    pub(in crate::app) fn next_level_progression<'a>(
        profile: &'a ClassMagicProfile,
        class_id: &ContentId,
        class_level: u8,
    ) -> std::result::Result<(&'a ClassMagicProgression, &'a ClassMagicProgression, u8), String>
    {
        if profile.class_progression.is_empty() {
            return Err(format!(
                "Class `{class_id}` has no complete level-up progression table."
            ));
        }
        let previous_row = profile.progression_at(class_level).ok_or_else(|| {
            format!("Class `{class_id}` has no progression row for level {class_level}.")
        })?;
        let next_level = class_level
            .checked_add(1)
            .ok_or_else(|| "Class level cannot exceed 255.".to_owned())?;
        let next_row = profile.progression_at(next_level).ok_or_else(|| {
            format!("Class `{class_id}` has no progression row for level {next_level}.")
        })?;
        Ok((previous_row, next_row, next_level))
    }

    pub(in crate::app) fn level_up_candidate_character(
        character: &CharacterAggregate,
        catalog: &RulesetCatalog,
        class_id: &ContentId,
        next_level: u8,
    ) -> std::result::Result<CharacterAggregate, String> {
        let mut candidate = character.clone();
        if let Some(class) = candidate
            .classes
            .iter_mut()
            .find(|class| &class.class_id == class_id)
        {
            class.level = next_level;
            Ok(candidate)
        } else {
            catalog.prepare_multiclass_entry(character, class_id)
        }
    }

    pub(in crate::app) fn validate_known_spell_totals(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
        previous_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let mut known_cantrips = 0_usize;
        let mut known_spells = 0_usize;
        let bonus_spells = character
            .spellcasting
            .bonus_spells
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        if bonus_spells.len() != character.spellcasting.bonus_spells.len()
            || bonus_spells
                .iter()
                .any(|spell| !character.spellcasting.known_spells.contains(*spell))
        {
            return Err("Bonus spell records must be unique and already known.".to_owned());
        }
        for spell_id in &character.spellcasting.known_spells {
            let Some(spell) = campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == spell_id)
            else {
                return Err(format!(
                    "Known spell `{spell_id}` has no definition in the active ruleset."
                ));
            };
            if bonus_spells.contains(spell_id) {
                continue;
            }
            if spell.level == 0 {
                known_cantrips += 1;
            } else {
                known_spells += 1;
            }
        }
        if known_cantrips != usize::from(previous_row.cantrips_known)
            || known_spells != usize::from(previous_row.spells_known)
        {
            return Err(format!(
                "Known spell totals do not match the level {} table (cantrips {known_cantrips}/{}, spells {known_spells}/{}).",
                previous_row.class_level, previous_row.cantrips_known, previous_row.spells_known
            ));
        }
        Ok(())
    }

    pub(in crate::app) fn validate_known_metamagic_options(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
        profile: &ClassMagicProfile,
        previous_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let Some(category_id) = profile.metamagic_category.as_ref() else {
            return if previous_row.metamagic_options == 0 {
                Ok(())
            } else {
                Err(format!(
                    "Class `{}` has no Metamagic option category.",
                    profile.class_id
                ))
            };
        };
        let known = character.selections.get(category_id).map_or(0, Vec::len);
        if known != usize::from(previous_row.metamagic_options) {
            return Err(format!(
                "Known Metamagic choices do not match the level {} class table ({known}/{}).",
                previous_row.class_level, previous_row.metamagic_options
            ));
        }
        let Some(category) = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| &category.id == category_id)
        else {
            return Err(format!("Metamagic category `{category_id}` is missing."));
        };
        if category.kind != CharacterChoiceKind::Metamagic {
            return Err(format!(
                "Metamagic category `{category_id}` has the wrong choice kind."
            ));
        }
        if character.selections.get(category_id).is_some_and(|known| {
            known.iter().enumerate().any(|(index, id)| {
                known[..index].contains(id)
                    || !category.options.contains(id)
                    || !campaign
                        .ruleset
                        .catalog
                        .options
                        .iter()
                        .any(|option| &option.id == id && &option.category == category_id)
            })
        }) {
            return Err(format!(
                "Known Metamagic choices contain a duplicate or unavailable option from `{category_id}`."
            ));
        }
        Ok(())
    }

    pub(in crate::app) fn level_up_modes_for(workflow: &LevelUpWorkflow) -> Vec<LevelUpMode> {
        let mut modes = Vec::with_capacity(5 + workflow.feature_choices.len());
        if workflow.class_options.len() > 1 {
            modes.push(LevelUpMode::Class);
        }
        if workflow.cantrips_required > 0 {
            modes.push(LevelUpMode::Cantrips);
        }
        if workflow.spells_required > 0 {
            modes.push(LevelUpMode::Spells);
        }
        if workflow.replacements_allowed > 0 {
            modes.push(LevelUpMode::Replacements);
        }
        if workflow.metamagic_required > 0 {
            modes.push(LevelUpMode::Metamagic);
        }
        modes.extend(
            workflow
                .feature_choices
                .iter()
                .enumerate()
                .map(|(index, _)| LevelUpMode::FeatureChoices(index)),
        );
        modes.push(LevelUpMode::Review);
        modes
    }
}
