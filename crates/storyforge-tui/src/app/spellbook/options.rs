//! Flexible Casting, Metamagic choices, and cast previews.

use super::super::{
    App, AtomicEffect, CharacterResource, ContentId, FlexibleCastingAction, FlexibleCastingDraft,
    FlexibleCastingMode, FlexibleCastingProfile, FmtWrite, GameCommand, GameEvent, MagicCommand,
    MagicEvent, MagicRules, Result, SpellCastResolution, SpellDefinition, SpellEffect,
    SpellPreparation,
};

impl App {
    pub(in crate::app) fn flexible_casting_data(
        &self,
    ) -> Option<(FlexibleCastingProfile, ContentId, CharacterResource)> {
        let (campaign, character) = (
            self.campaign.as_ref()?,
            self.engine.state().character.as_ref()?,
        );
        let [class] = character.classes.as_slice() else {
            return None;
        };
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)?;
        let flexible = profile.flexible_casting.as_ref()?;
        if class.level < flexible.minimum_class_level {
            return None;
        }
        let magic = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()??;
        let resource_id = magic.sorcery_point_resource()?.clone();
        let resource = *character.resources.get(&resource_id)?;
        Some((flexible.clone(), resource_id, resource))
    }

    pub(in crate::app) fn flexible_casting_slot_levels(
        &self,
        mode: FlexibleCastingMode,
    ) -> Vec<u8> {
        let Some((profile, _, sorcery_points)) = self.flexible_casting_data() else {
            return Vec::new();
        };
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.bonus_action_used || combat.outcome.is_some())
        {
            return Vec::new();
        }
        match mode {
            FlexibleCastingMode::CreateSlot => profile
                .create_slot_costs
                .iter()
                .filter_map(|(level, cost)| {
                    (sorcery_points.current >= i32::from(*cost)).then_some(*level)
                })
                .collect(),
            FlexibleCastingMode::ConvertSlot => {
                let mut levels = character
                    .spellcasting
                    .slots
                    .iter()
                    .filter_map(|(level, slot)| {
                        (slot.current > 0
                            && slot.current <= slot.maximum
                            && sorcery_points.current + i32::from(*level) <= sorcery_points.maximum)
                            .then_some(*level)
                    })
                    .chain(character.spellcasting.temporary_slots.iter().filter_map(
                        |(level, count)| {
                            (*count > 0
                                && sorcery_points.current + i32::from(*level)
                                    <= sorcery_points.maximum)
                                .then_some(*level)
                        },
                    ))
                    .collect::<Vec<_>>();
                levels.sort_unstable();
                levels.dedup();
                levels
            }
        }
    }

    pub(in crate::app) fn begin_flexible_casting(&mut self) {
        if self.spellbook_cast_pending {
            self.creation_message =
                Some("Finish or cancel the staged spell cast first.".to_owned());
            return;
        }
        if self.flexible_casting_data().is_none() {
            self.creation_message = Some(
                "Flexible Casting is unavailable for this character's class or level.".to_owned(),
            );
            return;
        }
        if let Some(combat) = self.engine.state().combat.as_ref() {
            if combat.outcome.is_some() {
                self.creation_message =
                    Some("Flexible Casting is unavailable after a duel has ended.".to_owned());
                return;
            }
            if combat.bonus_action_used {
                self.creation_message =
                    Some("The bonus action has already been used this round.".to_owned());
                return;
            }
        }
        let create_levels = self.flexible_casting_slot_levels(FlexibleCastingMode::CreateSlot);
        let convert_levels = self.flexible_casting_slot_levels(FlexibleCastingMode::ConvertSlot);
        let (mode, levels) = if create_levels.is_empty() {
            (FlexibleCastingMode::ConvertSlot, convert_levels)
        } else {
            (FlexibleCastingMode::CreateSlot, create_levels)
        };
        let Some(slot_level) = levels.first().copied() else {
            self.creation_message =
                Some("No Flexible Casting conversion is currently affordable.".to_owned());
            return;
        };
        self.spellbook_cast_pending = false;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.flexible_casting_draft = Some(FlexibleCastingDraft { mode, slot_level });
        self.creation_message = None;
    }

    pub(in crate::app) fn cycle_flexible_casting_mode(&mut self) {
        let Some(draft) = self.flexible_casting_draft else {
            return;
        };
        let next_mode = match draft.mode {
            FlexibleCastingMode::CreateSlot => FlexibleCastingMode::ConvertSlot,
            FlexibleCastingMode::ConvertSlot => FlexibleCastingMode::CreateSlot,
        };
        let levels = self.flexible_casting_slot_levels(next_mode);
        if let Some(slot_level) = levels.first().copied() {
            self.flexible_casting_draft = Some(FlexibleCastingDraft {
                mode: next_mode,
                slot_level,
            });
            self.creation_message = None;
        }
    }

    pub(in crate::app) fn move_flexible_casting_slot(&mut self, direction: isize) {
        let Some(mut draft) = self.flexible_casting_draft else {
            return;
        };
        let levels = self.flexible_casting_slot_levels(draft.mode);
        let Some(current) = levels.iter().position(|level| *level == draft.slot_level) else {
            return;
        };
        let next = current
            .saturating_add_signed(direction)
            .min(levels.len() - 1);
        if let Some(slot_level) = levels.get(next) {
            draft.slot_level = *slot_level;
            self.flexible_casting_draft = Some(draft);
        }
    }

    pub(in crate::app) fn confirm_flexible_casting(&mut self) {
        let Some(draft) = self.flexible_casting_draft else {
            return;
        };
        let action = match draft.mode {
            FlexibleCastingMode::CreateSlot => FlexibleCastingAction::CreateSlot {
                slot_level: draft.slot_level,
            },
            FlexibleCastingMode::ConvertSlot => FlexibleCastingAction::ConvertSlot {
                slot_level: draft.slot_level,
            },
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::FlexibleCasting { action });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.flexible_casting_draft = None;
        self.creation_message = match self.persist_save() {
            Ok(()) => Some("Flexible Casting conversion completed.".to_owned()),
            Err(error) => Some(format!("Conversion succeeded, but save failed: {error}")),
        };
    }

    pub(crate) fn spellbook_flexible_casting_status(&self) -> Option<String> {
        let (profile, _, resource) = self.flexible_casting_data()?;
        let character = self.engine.state().character.as_ref()?;
        let temporary = character
            .spellcasting
            .temporary_slots
            .iter()
            .map(|(level, count)| format!("Level {level} × {count}"))
            .collect::<Vec<_>>();
        let mut status = format!("Sorcery Points: {}/{}", resource.current, resource.maximum);
        if temporary.is_empty() {
            status.push_str("\nTemporary slots: none");
        } else {
            let _ = write!(
                status,
                "\nTemporary slots (lost on long rest): {}",
                temporary.join(", ")
            );
        }
        if let Some(draft) = self.flexible_casting_draft {
            let conversion = match draft.mode {
                FlexibleCastingMode::CreateSlot => {
                    let cost = profile
                        .create_slot_costs
                        .get(&draft.slot_level)
                        .copied()
                        .unwrap_or_default();
                    format!(
                        "Create level {} slot for {} Sorcery Points",
                        draft.slot_level, cost
                    )
                }
                FlexibleCastingMode::ConvertSlot => format!(
                    "Convert one level {} slot into {} Sorcery Points",
                    draft.slot_level, draft.slot_level
                ),
            };
            let _ = write!(
                status,
                "\n{conversion} — Tab changes mode, arrows choose level, Enter confirms, Esc cancels."
            );
        } else if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.bonus_action_used)
        {
            status.push_str("\nBonus action used this round.");
        } else {
            status.push_str("\nf opens Flexible Casting conversions.");
        }
        Some(status)
    }

    pub(in crate::app) fn spellbook_cast_modes(&self) -> Vec<(Option<ContentId>, Option<u8>)> {
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .copied()
        else {
            return Vec::new();
        };
        if spell.level == 0 {
            let mut modes = vec![(None, None)];
            if spell.casting.cantrip_slot_upcast {
                modes.extend(
                    self.spellbook_cast_slot_options()
                        .into_iter()
                        .map(|level| (None, Some(level))),
                );
            }
            return modes;
        }
        let mut modes = Vec::new();
        let pending_spell_reaction = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some());
        if !pending_spell_reaction
            && let Some((resource, cast_level)) =
                self.engine
                    .state()
                    .character
                    .as_ref()
                    .and_then(|character| {
                        self.campaign
                            .as_ref()?
                            .ruleset
                            .catalog
                            .available_free_spell_cast(character, &spell.id)
                    })
        {
            modes.push((Some(resource), Some(cast_level)));
        }
        modes.extend(
            self.spellbook_cast_slot_options()
                .into_iter()
                .map(|level| (None, Some(level))),
        );
        modes
    }

    pub(in crate::app) fn spellbook_character_level(&self) -> u8 {
        self.engine
            .state()
            .character
            .as_ref()
            .map(|character| {
                character
                    .classes
                    .iter()
                    .map(|class| u16::from(class.level))
                    .sum::<u16>()
            })
            .and_then(|level| u8::try_from(level).ok())
            .or_else(|| {
                self.engine
                    .state()
                    .player_character
                    .as_ref()
                    .map(|character| character.level)
            })
            .unwrap_or_default()
    }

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

impl App {
    /// Returns the current character's known spells in their stored order.
    #[must_use]
    pub(crate) fn spellbook_entries(&self) -> Vec<&SpellDefinition> {
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        if let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_enemy_attack.as_ref())
        {
            return pending
                .available_spells
                .iter()
                .filter_map(|spell_id| {
                    campaign
                        .ruleset
                        .catalog
                        .spells
                        .iter()
                        .find(|spell| &spell.id == spell_id)
                })
                .collect();
        }
        let pending_spell_reaction = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some());
        character
            .spellcasting
            .known_spells
            .iter()
            .filter_map(|spell_id| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == spell_id)
            })
            .filter(|spell| {
                !pending_spell_reaction
                    || (spell.casting.reaction_trigger
                        == Some(storyforge_core::SpellReactionTrigger::WhenOpponentCastsSpell)
                        && spell.effects.iter().any(|effect| {
                            matches!(effect, SpellEffect::InterruptHostileSpell { .. })
                        }))
            })
            .collect()
    }

    pub(crate) fn spellbook_can_cast_selected_as_ritual(&self) -> bool {
        self.spellbook_entries()
            .get(self.spellbook_selected)
            .is_some_and(|spell| self.engine.can_cast_ritual_spell(&spell.id))
    }

    /// Resolves the active class's spell preparation policy from core rules.
    ///
    /// A missing profile leaves the spellbook view-only. Multiclass errors are
    /// retained for display rather than guessed at in the TUI.
    pub(crate) fn spellbook_preparation_policy(&self) -> Result<Option<SpellPreparation>, String> {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return Ok(None);
        };
        campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .map(|rules| rules.map(|rules| rules.preparation_policy()))
            .map_err(|error| error.to_string())
    }

    pub(in crate::app) fn spellbook_cast_slot_options(&self) -> Vec<u8> {
        let entries = self.spellbook_entries();
        let Some(spell) = entries.get(self.spellbook_selected) else {
            return Vec::new();
        };
        if spell.level == 0 && !spell.casting.cantrip_slot_upcast {
            return Vec::new();
        }
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        let mut levels =
            character
                .spellcasting
                .slots
                .iter()
                .filter_map(|(level, resource)| {
                    (*level >= spell.level.max(1) && resource.current > 0).then_some(*level)
                })
                .chain(character.spellcasting.temporary_slots.iter().filter_map(
                    |(level, count)| (*level >= spell.level.max(1) && *count > 0).then_some(*level),
                ))
                .collect::<Vec<_>>();
        levels.sort_unstable();
        levels.dedup();
        levels
    }
}
