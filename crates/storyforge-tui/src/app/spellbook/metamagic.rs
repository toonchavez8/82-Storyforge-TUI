//! Stage Metamagic choices and compute cast previews from the active ruleset.

use super::super::{
    App, AtomicEffect, ContentId, MagicCommand, MagicEvent, MagicRules, Result,
    SpellCastResolution, SpellPreparation,
};

impl App {
    pub(in crate::app) fn learned_spellbook_metamagic(&self) -> Vec<(ContentId, String, String)> {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return Vec::new();
        };
        let [class] = character.classes.as_slice() else {
            return Vec::new();
        };
        let Some(category) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)
            .and_then(|profile| profile.metamagic_category.as_ref())
        else {
            return Vec::new();
        };
        let mut learned = character
            .selections
            .get(category)
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>();
        for feature_id in &character.features {
            let Some(feature) = campaign
                .ruleset
                .catalog
                .features
                .iter()
                .find(|feature| &feature.id == feature_id)
            else {
                continue;
            };
            for effect in &feature.effects {
                if let AtomicEffect::GrantMetamagicOption(option_id) = effect
                    && !learned.contains(option_id)
                {
                    learned.push(option_id.clone());
                }
            }
        }
        campaign
            .ruleset
            .catalog
            .options
            .iter()
            .filter(|option| {
                &option.category == category
                    && option.metamagic.is_some()
                    && learned.contains(&option.id)
            })
            .map(|option| {
                (
                    option.id.clone(),
                    option.title.clone(),
                    option.description.clone(),
                )
            })
            .collect()
    }

    pub(in crate::app) fn toggle_spellbook_metamagic_selection(&mut self) {
        if !self.spellbook_cast_pending {
            return;
        }
        if self.spellbook_cast_ritual {
            self.creation_message = Some("Ritual casts do not use Metamagic.".to_owned());
            return;
        }
        if self.spellbook_metamagic_selection_open {
            self.spellbook_metamagic_selection_open = false;
            self.creation_message = None;
            return;
        }
        let choices = self.learned_spellbook_metamagic();
        if choices.is_empty() {
            self.creation_message = Some(
                "This character has no learned Metamagic options for the staged cast.".to_owned(),
            );
            return;
        }
        self.spellbook_metamagic_cursor = self.spellbook_metamagic_cursor.min(choices.len() - 1);
        self.spellbook_metamagic_selection_open = true;
        self.creation_message = None;
    }

    pub(in crate::app) fn cycle_spellbook_fierce_spell_increase(&mut self) {
        if !self.spellbook_cast_pending
            || self.spellbook_cast_ritual
            || self.spellbook_metamagic_selection_open
        {
            return;
        }
        let maximum = self.spellbook_fierce_spell_maximum_increase();
        let choices = (0..=maximum)
            .filter(|increase| self.spellbook_cast_preview_with_fierce(*increase).is_ok())
            .collect::<Vec<_>>();
        if choices.len() < 2 {
            self.creation_message = Some(
                "Fierce Spell is unavailable for this character, spell, or cast level.".to_owned(),
            );
            return;
        }
        let current = choices
            .iter()
            .position(|increase| *increase == self.spellbook_cast_fierce_spell_level_increase)
            .unwrap_or_default();
        self.spellbook_cast_fierce_spell_level_increase = choices[(current + 1) % choices.len()];
        self.creation_message = if self.spellbook_cast_fierce_spell_level_increase == 0 {
            Some("Fierce Spell cleared from this cast.".to_owned())
        } else {
            self.spellbook_cast_fierce_spell_summary()
        };
    }

    pub(in crate::app) fn spellbook_fierce_spell_maximum_increase(&self) -> u8 {
        let Some(character) = self.engine.state().character.as_ref() else {
            return 0;
        };
        let [class] = character.classes.as_slice() else {
            return 0;
        };
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)
            })
            .and_then(|profile| profile.fierce_spell.as_ref())
            .filter(|feature| class.level >= feature.minimum_class_level)
            .map_or(0, |feature| feature.maximum_level_increase)
    }

    pub(crate) fn spellbook_cast_fierce_spell_available(&self) -> bool {
        self.spellbook_cast_pending
            && !self.spellbook_cast_ritual
            && self.spellbook_fierce_spell_maximum_increase() > 0
            && self.spellbook_cast_preview_with_fierce(1).is_ok()
    }

    pub(crate) fn spellbook_cast_fierce_spell_summary(&self) -> Option<String> {
        let increase = self.spellbook_cast_fierce_spell_level_increase;
        if increase == 0 {
            return None;
        }
        let character = self.engine.state().character.as_ref()?;
        let [class] = character.classes.as_slice() else {
            return None;
        };
        let feature = self
            .campaign
            .as_ref()?
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)?
            .fierce_spell
            .as_ref()?;
        let cost = increase.checked_mul(feature.sorcery_points_per_level)?;
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!(
            "Fierce Spell: +{increase} spell level ({cost} {unit})"
        ))
    }

    pub(in crate::app) fn cycle_spellbook_resistant_spell_increase(&mut self) {
        if !self.spellbook_cast_pending
            || self.spellbook_cast_ritual
            || self.spellbook_metamagic_selection_open
        {
            return;
        }
        let maximum = self.spellbook_resistant_spell_maximum_increase();
        let choices = (0..=maximum)
            .filter(|increase| {
                self.spellbook_cast_preview_with_resistant(*increase)
                    .is_ok()
            })
            .collect::<Vec<_>>();
        if choices.len() < 2 {
            self.creation_message =
                Some("Resistant Spell is unavailable for this character or cast level.".to_owned());
            return;
        }
        let current = choices
            .iter()
            .position(|increase| *increase == self.spellbook_cast_resistant_spell_level_increase)
            .unwrap_or_default();
        self.spellbook_cast_resistant_spell_level_increase = choices[(current + 1) % choices.len()];
        self.creation_message = if self.spellbook_cast_resistant_spell_level_increase == 0 {
            Some("Resistant Spell cleared from this cast.".to_owned())
        } else {
            self.spellbook_cast_resistant_spell_summary()
        };
    }

    pub(in crate::app) fn spellbook_resistant_spell_maximum_increase(&self) -> u8 {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return 0;
        };
        campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()
            .flatten()
            .map_or(0, |rules| {
                rules.maximum_resistant_spell_level_increase(
                    self.spellbook_cast_slot,
                    self.spellbook_cast_fierce_spell_level_increase,
                )
            })
    }

    pub(crate) fn spellbook_cast_resistant_spell_available(&self) -> bool {
        self.spellbook_cast_pending
            && !self.spellbook_cast_ritual
            && self.spellbook_resistant_spell_maximum_increase() > 0
            && self.spellbook_cast_preview_with_resistant(1).is_ok()
    }

    pub(crate) fn spellbook_cast_resistant_spell_summary(&self) -> Option<String> {
        let increase = self.spellbook_cast_resistant_spell_level_increase;
        if increase == 0 {
            return None;
        }
        let (campaign, character) = (
            self.campaign.as_ref()?,
            self.engine.state().character.as_ref()?,
        );
        let rules = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()??;
        let cost = increase.checked_mul(rules.resistant_spell_sorcery_points_per_level()?)?;
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!(
            "Resistant Spell: +{increase} defensive spell level ({cost} {unit})"
        ))
    }

    pub(crate) fn spellbook_cast_sorcery_point_cost(&self) -> Option<u8> {
        self.spellbook_cast_preview()
            .ok()
            .map(|resolution| resolution.sorcery_points_spent)
            .filter(|cost| *cost > 0)
    }

    pub(in crate::app) fn move_spellbook_metamagic_cursor(&mut self, direction: isize) {
        if !self.spellbook_metamagic_selection_open {
            return;
        }
        let choices = self.learned_spellbook_metamagic();
        if choices.is_empty() {
            return;
        }
        self.spellbook_metamagic_cursor = self
            .spellbook_metamagic_cursor
            .saturating_add_signed(direction)
            .min(choices.len() - 1);
    }

    pub(in crate::app) fn toggle_spellbook_metamagic_choice(&mut self) {
        if !self.spellbook_metamagic_selection_open {
            return;
        }
        let Some((option, _, _)) = self
            .learned_spellbook_metamagic()
            .get(self.spellbook_metamagic_cursor)
            .cloned()
        else {
            self.creation_message = Some("No Metamagic option is selected.".to_owned());
            return;
        };
        if let Some(index) = self
            .spellbook_cast_metamagic_options
            .iter()
            .position(|selected| selected == &option)
        {
            self.spellbook_cast_metamagic_options.remove(index);
        } else if self.spellbook_cast_metamagic_options.len() >= 2 {
            self.creation_message =
                Some("A spell can use at most two Metamagic options.".to_owned());
            return;
        } else {
            self.spellbook_cast_metamagic_options.push(option);
        }
        self.creation_message = self
            .spellbook_cast_preview()
            .err()
            .map(|reason| format!("Metamagic preview: {reason}"));
    }

    pub(crate) fn spellbook_metamagic_selection_text(&self) -> Option<String> {
        if !self.spellbook_metamagic_selection_open {
            return None;
        }
        let choices = self.learned_spellbook_metamagic();
        let mut lines = vec!["Metamagic choices (up to two):".to_owned()];
        for (index, (id, title, description)) in choices.iter().enumerate() {
            let marker = if index == self.spellbook_metamagic_cursor {
                ">"
            } else {
                " "
            };
            let selected = if self.spellbook_cast_metamagic_options.contains(id) {
                "[x]"
            } else {
                "[ ]"
            };
            lines.push(format!("{marker} {selected} {title}: {description}"));
        }
        lines.push(format!(
            "Selected: {}/2. Up/Down moves; Enter toggles; Esc closes.",
            self.spellbook_cast_metamagic_options.len()
        ));
        Some(lines.join("\n"))
    }

    pub(crate) fn spellbook_cast_metamagic_summary(&self) -> Option<String> {
        if self.spellbook_cast_metamagic_options.is_empty() {
            return None;
        }
        let resolution = self.spellbook_cast_preview().ok()?;
        let choices = self.learned_spellbook_metamagic();
        let titles = self
            .spellbook_cast_metamagic_options
            .iter()
            .map(|id| {
                choices
                    .iter()
                    .find(|(choice, _, _)| choice == id)
                    .map_or_else(|| id.to_string(), |(_, title, _)| title.clone())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let (fierce_cost, resistant_cost) = self
            .engine
            .state()
            .character
            .as_ref()
            .and_then(|character| {
                let [class] = character.classes.as_slice() else {
                    return None;
                };
                let profile = self
                    .campaign
                    .as_ref()?
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)?;
                let fierce_cost = profile.fierce_spell.as_ref().map_or(0, |feature| {
                    self.spellbook_cast_fierce_spell_level_increase
                        .saturating_mul(feature.sorcery_points_per_level)
                });
                let resistant_cost = profile.resistant_spell.as_ref().map_or(0, |feature| {
                    self.spellbook_cast_resistant_spell_level_increase
                        .saturating_mul(feature.sorcery_points_per_level)
                });
                Some((fierce_cost, resistant_cost))
            })
            .unwrap_or_default();
        let cost = resolution
            .sorcery_points_spent
            .saturating_sub(fierce_cost)
            .saturating_sub(resistant_cost);
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!("Metamagic: {titles} ({cost} {unit})"))
    }

    pub(crate) fn spellbook_cast_preview(&self) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            self.spellbook_cast_fierce_spell_level_increase,
            self.spellbook_cast_resistant_spell_level_increase,
        )
    }

    pub(in crate::app) fn spellbook_cast_preview_with_fierce(
        &self,
        fierce_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            fierce_spell_level_increase,
            self.spellbook_cast_resistant_spell_level_increase,
        )
    }

    pub(in crate::app) fn spellbook_cast_preview_with_resistant(
        &self,
        resistant_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            self.spellbook_cast_fierce_spell_level_increase,
            resistant_spell_level_increase,
        )
    }

    pub(in crate::app) fn spellbook_cast_preview_with_adjustments(
        &self,
        fierce_spell_level_increase: u8,
        resistant_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        let campaign = self
            .campaign
            .as_ref()
            .ok_or_else(|| "Load a ruleset campaign before casting a spell.".to_owned())?;
        let character = self.engine.state().character.as_ref().ok_or_else(|| {
            "Spell casting requires an installed ruleset-aware character.".to_owned()
        })?;
        let entries = self.spellbook_entries();
        let spell = entries
            .get(self.spellbook_selected)
            .ok_or_else(|| "Select a known spell first.".to_owned())?;
        let rules = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .map_err(|error| error.to_string())?
            .unwrap_or_else(|| {
                MagicRules::new(9, SpellPreparation::KnownSpells)
                    .expect("the built-in magic fallback is valid")
            });
        let command = if self.spellbook_cast_ritual {
            MagicCommand::CastRitual {
                spell: spell.id.clone(),
                character_level: self.spellbook_character_level(),
            }
        } else if fierce_spell_level_increase > 0 || resistant_spell_level_increase > 0 {
            MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            }
        } else {
            match (
                self.spellbook_cast_free_resource.as_ref(),
                self.spellbook_cast_metamagic_options.is_empty(),
            ) {
                (Some(resource), false) => MagicCommand::CastFreeSpellWithMetamagic {
                    spell: spell.id.clone(),
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                },
                (Some(resource), true) => MagicCommand::CastFreeSpell {
                    spell: spell.id.clone(),
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                },
                (None, false) => MagicCommand::CastSpellWithMetamagic {
                    spell: spell.id.clone(),
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                },
                (None, true) => MagicCommand::CastSpell {
                    spell: spell.id.clone(),
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                },
            }
        };
        let events = rules.handle(
            &character.spellcasting,
            &command,
            &campaign.ruleset.catalog.spells,
        );
        if let [MagicEvent::MagicCommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        let resolution = events
            .into_iter()
            .find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            })
            .ok_or_else(|| "The spell did not produce a cast preview.".to_owned())?;
        self.engine.validate_spell_components(&resolution)?;
        Ok(resolution)
    }
}
