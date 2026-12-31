//! Resolve Flexible Casting conversions and expose available cast modes.

use super::super::{
    App, CharacterResource, ContentId, FlexibleCastingAction, FlexibleCastingProfile, FmtWrite,
    GameCommand, GameEvent,
};

/// Which direction the spellbook's Flexible Casting chooser is operating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlexibleCastingMode {
    /// Turn available class resources into a spell slot.
    CreateSlot,
    /// Turn an available spell slot into class resources.
    ConvertSlot,
}

/// Unsaved Flexible Casting choice shown before the core command is dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlexibleCastingDraft {
    pub(crate) mode: FlexibleCastingMode,
    pub(crate) slot_level: u8,
}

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
}
