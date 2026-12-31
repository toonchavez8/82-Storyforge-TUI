//! Available spells and feature choices for a level-up draft.

use super::super::{
    App, CharacterOptionDefinition, ContentId, LevelUpMode, SpellDefinition, apply_option,
};
use super::workflow::option_matches_spell_level;

impl App {
    /// Returns the modes configured for the open level-up draft.
    pub(crate) fn level_up_modes(&self) -> Vec<LevelUpMode> {
        self.level_up
            .as_ref()
            .map_or_else(Vec::new, Self::level_up_modes_for)
    }

    /// Returns the display name of a class in the level-up chooser.
    pub(crate) fn level_up_class_title(&self, id: &ContentId) -> String {
        let title = self
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .classes
                    .iter()
                    .find(|class| &class.id == id)
            })
            .map_or_else(|| id.to_string(), |class| class.title.clone());
        if self
            .engine
            .state()
            .character
            .as_ref()
            .is_some_and(|character| !character.classes.iter().any(|class| &class.class_id == id))
        {
            format!("{title} (new class)")
        } else {
            title
        }
    }

    /// Returns available spells for the active level-up mode.
    #[must_use]
    pub(crate) fn level_up_candidates(&self) -> Vec<&SpellDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        if matches!(
            workflow.mode,
            LevelUpMode::Class
                | LevelUpMode::Metamagic
                | LevelUpMode::FeatureChoices(_)
                | LevelUpMode::Review
        ) {
            return Vec::new();
        }
        let Some(profile) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == workflow.class_id)
        else {
            return Vec::new();
        };
        let granted_spells = profile
            .spell_grants
            .iter()
            .filter(|grant| grant.source == workflow.class_id)
            .flat_map(|grant| grant.spells.iter())
            .collect::<Vec<_>>();
        let mut known_after_replacements = character
            .spellcasting
            .known_spells
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        for replacement in &workflow.selection.replacements {
            known_after_replacements.remove(&replacement.previous);
            known_after_replacements.insert(&replacement.replacement);
        }
        let spells = &campaign.ruleset.catalog.spells;
        let pending_spell = workflow
            .pending_replacement_source
            .as_ref()
            .and_then(|previous| spells.iter().find(|spell| &spell.id == previous));

        spells
            .iter()
            .filter(|spell| match workflow.mode {
                LevelUpMode::Cantrips => {
                    let selected = workflow.selection.new_cantrips.contains(&spell.id);
                    spell.level == 0
                        && granted_spells.contains(&&spell.id)
                        && (selected
                            || (!known_after_replacements.contains(&spell.id)
                                && !workflow.selection.new_spells.contains(&spell.id)))
                }
                LevelUpMode::Spells => {
                    let selected = workflow.selection.new_spells.contains(&spell.id);
                    spell.level > 0
                        && spell.level <= workflow.maximum_spell_level
                        && granted_spells.contains(&&spell.id)
                        && (selected
                            || (!known_after_replacements.contains(&spell.id)
                                && !workflow.selection.new_cantrips.contains(&spell.id)))
                }
                LevelUpMode::Replacements => {
                    if let Some(previous) = pending_spell {
                        profile.allows_replacement_levels(
                            previous.level,
                            spell.level,
                            workflow.maximum_spell_level,
                        ) && granted_spells.contains(&&spell.id)
                            && !workflow.selection.new_spells.contains(&spell.id)
                            && !workflow.selection.new_cantrips.contains(&spell.id)
                            && !workflow
                                .selection
                                .replacements
                                .iter()
                                .any(|replacement| replacement.replacement == spell.id)
                            && !known_after_replacements.contains(&spell.id)
                    } else {
                        workflow.selection.replacements.len() < workflow.replacements_allowed
                            && (spell.level > 0 || profile.allow_cantrip_replacements)
                            && known_after_replacements.contains(&spell.id)
                            && !character.spellcasting.bonus_spells.contains(&spell.id)
                            && !workflow
                                .selection
                                .replacements
                                .iter()
                                .any(|replacement| replacement.previous == spell.id)
                    }
                }
                LevelUpMode::Class
                | LevelUpMode::Metamagic
                | LevelUpMode::FeatureChoices(_)
                | LevelUpMode::Review => false,
            })
            .collect()
    }

    /// Returns the Metamagic options offered by the active class profile.
    #[must_use]
    pub(crate) fn level_up_metamagic_candidates(&self) -> Vec<&CharacterOptionDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        if workflow.mode != LevelUpMode::Metamagic {
            return Vec::new();
        }
        let Some(profile) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == workflow.class_id)
        else {
            return Vec::new();
        };
        let Some(category_id) = profile.metamagic_category.as_ref() else {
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
        let known = character
            .selections
            .get(category_id)
            .map_or(&[][..], Vec::as_slice);
        category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id && &option.category == category_id)
            })
            .filter(|option| {
                workflow.selection.new_metamagic.contains(&option.id) || !known.contains(&option.id)
            })
            .collect()
    }

    /// Returns available class or school options for the active level-up grant.
    #[must_use]
    pub(crate) fn level_up_feature_choice_candidates(&self) -> Vec<&CharacterOptionDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        let LevelUpMode::FeatureChoices(index) = workflow.mode else {
            return Vec::new();
        };
        let Some(grant) = workflow.feature_choices.get(index) else {
            return Vec::new();
        };
        let Some(category) = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id == grant.category)
        else {
            return Vec::new();
        };
        let known = character
            .selections
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let staged = workflow
            .selection
            .new_feature_choices
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let Ok(mut next_level_character) = Self::level_up_candidate_character(
            character,
            &campaign.ruleset.catalog,
            &workflow.class_id,
            workflow.next_level,
        ) else {
            return Vec::new();
        };
        next_level_character
            .spellcasting
            .known_spells
            .extend(workflow.selection.new_spells.iter().cloned());
        for previous_grant in workflow.feature_choices.iter().take(index) {
            let Some(selected) = workflow
                .selection
                .new_feature_choices
                .get(&previous_grant.category)
            else {
                continue;
            };
            for option_id in selected {
                let Some(option) = campaign.ruleset.catalog.options.iter().find(|option| {
                    option.id == *option_id && option.category == previous_grant.category
                }) else {
                    continue;
                };
                let _ = apply_option(&mut next_level_character, option, &campaign.ruleset.catalog);
            }
        }

        category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id == *id && option.category == grant.category)
            })
            .filter(|option| {
                staged.contains(&option.id)
                    || (!known.contains(&option.id)
                        && option_matches_spell_level(
                            option,
                            grant,
                            &next_level_character,
                            &campaign.ruleset.catalog,
                        )
                        && option
                            .prerequisites
                            .iter()
                            .all(|predicate| next_level_character.satisfies(predicate)))
            })
            .collect()
    }

    /// Returns the minimum picks required for one grant after prior staged
    /// feature choices have been applied.
    #[must_use]
    pub(crate) fn level_up_feature_choice_minimum(&self, index: usize) -> u8 {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return 0;
        };
        let Some(grant) = workflow.feature_choices.get(index) else {
            return 0;
        };
        let Ok(mut next_level_character) = Self::level_up_candidate_character(
            character,
            &campaign.ruleset.catalog,
            &workflow.class_id,
            workflow.next_level,
        ) else {
            return 0;
        };
        for previous_grant in workflow.feature_choices.iter().take(index) {
            let Some(selected) = workflow
                .selection
                .new_feature_choices
                .get(&previous_grant.category)
            else {
                continue;
            };
            for option_id in selected {
                if let Some(option) = campaign.ruleset.catalog.options.iter().find(|option| {
                    option.id == *option_id && option.category == previous_grant.category
                }) {
                    let _ =
                        apply_option(&mut next_level_character, option, &campaign.ruleset.catalog);
                }
            }
        }
        grant
            .required_when
            .as_ref()
            .filter(|predicate| !next_level_character.satisfies(predicate))
            .map_or(grant.minimum, |_| 0)
    }

    /// Returns whether a spell has already been staged in the active section.
    pub(crate) fn level_up_candidate_selected(&self, spell_id: &ContentId) -> bool {
        let Some(workflow) = self.level_up.as_ref() else {
            return false;
        };
        match workflow.mode {
            LevelUpMode::Cantrips => workflow.selection.new_cantrips.contains(spell_id),
            LevelUpMode::Spells => workflow.selection.new_spells.contains(spell_id),
            LevelUpMode::Replacements => {
                workflow.pending_replacement_source.is_some()
                    && workflow
                        .selection
                        .replacements
                        .iter()
                        .any(|replacement| &replacement.replacement == spell_id)
            }
            LevelUpMode::Metamagic => workflow.selection.new_metamagic.contains(spell_id),
            LevelUpMode::FeatureChoices(index) => workflow
                .feature_choices
                .get(index)
                .and_then(|grant| workflow.selection.new_feature_choices.get(&grant.category))
                .is_some_and(|selected| selected.contains(spell_id)),
            LevelUpMode::Class => &workflow.class_id == spell_id,
            LevelUpMode::Review => false,
        }
    }
}
