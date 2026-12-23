//! Resolve casts, spend resources, and apply Metamagic.

use super::profiles::spend_spell_slot;
use super::scaling::{apply_cantrip_scaling, apply_metamagic_transformation, apply_slot_upcast};
use super::{
    CharacterSpellcasting, ContentId, MagicCommand, MagicError, MagicEvent, MagicRules,
    MetamagicTransformation, SpellCastIntent, SpellCastResolution, SpellDefinition, SpellEffect,
    SpellPreparation, find_spell, validate_spell_definition,
};

impl MagicRules {
    pub(super) fn cast_command(
        &self,
        state: &CharacterSpellcasting,
        command: &MagicCommand,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        let intent = match command {
            MagicCommand::CastSpell {
                spell,
                slot_level,
                character_level,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: *slot_level,
                character_level: *character_level,
                ritual: false,
                free_cast_resource: None,
                metamagic_options: &[],
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
            },
            MagicCommand::CastRitual {
                spell,
                character_level,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: None,
                character_level: *character_level,
                ritual: true,
                free_cast_resource: None,
                metamagic_options: &[],
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
            },
            MagicCommand::CastSpellWithMetamagic {
                spell,
                slot_level,
                character_level,
                metamagic_options,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: *slot_level,
                character_level: *character_level,
                ritual: false,
                free_cast_resource: None,
                metamagic_options,
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
            },
            MagicCommand::CastFreeSpell {
                spell,
                resource,
                cast_level,
                character_level,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: Some(*cast_level),
                character_level: *character_level,
                ritual: false,
                free_cast_resource: Some(resource),
                metamagic_options: &[],
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
            },
            MagicCommand::CastFreeSpellWithMetamagic {
                spell,
                resource,
                cast_level,
                character_level,
                metamagic_options,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: Some(*cast_level),
                character_level: *character_level,
                ritual: false,
                free_cast_resource: Some(resource),
                metamagic_options,
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
            },
            MagicCommand::CastSpellWithAdjustments {
                spell,
                slot_level,
                free_cast_resource,
                character_level,
                metamagic_options,
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            } => SpellCastIntent {
                spell_id: spell,
                slot_level: *slot_level,
                character_level: *character_level,
                ritual: false,
                free_cast_resource: free_cast_resource.as_ref(),
                metamagic_options,
                fierce_spell_level_increase: *fierce_spell_level_increase,
                resistant_spell_level_increase: *resistant_spell_level_increase,
            },
            _ => return Err(MagicError::InvalidEventSequence),
        };
        self.cast_spell(state, intent, spells)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "slot spending and effect expansion remain one ordered cast transition"
    )]
    fn cast_spell(
        &self,
        state: &CharacterSpellcasting,
        intent: SpellCastIntent<'_>,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        let SpellCastIntent {
            spell_id,
            slot_level,
            character_level,
            ritual,
            free_cast_resource,
            metamagic_options,
            fierce_spell_level_increase,
            resistant_spell_level_increase,
        } = intent;
        let spell = find_spell(spells, spell_id)?;
        validate_spell_definition(spell, self.maximum_spell_level)?;
        self.validate_cast_access(
            state,
            spell,
            spell_id,
            character_level,
            ritual,
            slot_level,
            free_cast_resource,
            metamagic_options,
            fierce_spell_level_increase,
            resistant_spell_level_increase,
        )?;
        let (sorcery_point_resource, sorcery_points_spent, fierce_effective_level) = self
            .resolve_cast_costs(
                spell.level,
                slot_level,
                metamagic_options,
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            )?;
        let automatic_spell_level_increase =
            if slot_level.is_some() && !ritual && free_cast_resource.is_none() {
                let selected_level = fierce_effective_level.or(slot_level).unwrap_or_default();
                let configured = spell
                    .tags
                    .iter()
                    .filter_map(|tag| self.tagged_spell_level_increases.get(tag))
                    .copied()
                    .max()
                    .unwrap_or_default();
                configured.min(
                    self.highest_available_spell_slot_level
                        .saturating_sub(selected_level),
                )
            } else {
                0
            };
        let mut effects = spell.effects.clone();
        let mut events = Vec::with_capacity(2);
        if spell.level == 0 {
            apply_cantrip_scaling(spell, &mut effects, character_level);
            if let Some(selected_slot) = slot_level {
                if !spell.casting.cantrip_slot_upcast {
                    return Err(MagicError::CantripDoesNotUseSlots);
                }
                if !(1..=self.maximum_spell_level).contains(&selected_slot) {
                    return Err(MagicError::InvalidSlotLevel {
                        spell_level: 1,
                        slot_level: selected_slot,
                        maximum: self.maximum_spell_level,
                    });
                }
                if let Some(slot_event) =
                    spend_spell_slot(state, selected_slot, free_cast_resource)?
                {
                    events.push(slot_event);
                }
                let effective_level = fierce_effective_level
                    .unwrap_or(selected_slot)
                    .saturating_add(automatic_spell_level_increase);
                apply_slot_upcast(spell, effective_level, &mut effects);
            }
        } else {
            let selected_slot = if ritual {
                spell.level
            } else {
                slot_level.ok_or(MagicError::SlotLevelRequired)?
            };
            if selected_slot < spell.level || selected_slot > self.maximum_spell_level {
                return Err(MagicError::InvalidSlotLevel {
                    spell_level: spell.level,
                    slot_level: selected_slot,
                    maximum: self.maximum_spell_level,
                });
            }
            if !ritual {
                if let Some(slot_event) =
                    spend_spell_slot(state, selected_slot, free_cast_resource)?
                {
                    events.push(slot_event);
                }
                let effective_level = fierce_effective_level
                    .unwrap_or(selected_slot)
                    .saturating_add(automatic_spell_level_increase);
                apply_slot_upcast(spell, effective_level, &mut effects);
            }
        }
        let (heightened_first_save, quickened_spell) = self.apply_metamagic_transformations(
            metamagic_options,
            spell.casting.time,
            &mut effects,
        )?;
        events.push(MagicEvent::SpellCastResolved {
            resolution: SpellCastResolution {
                spell: spell_id.clone(),
                slot_level: if ritual {
                    Some(spell.level)
                } else {
                    slot_level
                },
                character_level,
                free_cast_resource: free_cast_resource.cloned(),
                metamagic_options: metamagic_options.to_vec(),
                sorcery_point_resource,
                sorcery_points_spent,
                fierce_spell_level_increase,
                resistant_spell_level_increase,
                automatic_spell_level_increase,
                heightened_first_save,
                quickened_spell,
                quickened_spell_action_cantrip_only: !quickened_spell
                    || !self.quickened_spell_allows_leveled_action,
                prior_incantato_reveal: None,
                effects,
            },
        });
        Ok(events)
    }

    fn resolve_cast_costs(
        &self,
        spell_level: u8,
        slot_level: Option<u8>,
        metamagic_options: &[ContentId],
        fierce_spell_level_increase: u8,
        resistant_spell_level_increase: u8,
    ) -> Result<(Option<ContentId>, u8, Option<u8>), MagicError> {
        let (metamagic_cost, metamagic_resource) =
            self.resolve_metamagic(metamagic_options, spell_level)?;
        let (fierce_spell_cost, fierce_effective_level) =
            self.resolve_fierce_spell_cost(spell_level, slot_level, fierce_spell_level_increase)?;
        let resistant_spell_cost = self.resolve_resistant_spell_cost(
            slot_level,
            fierce_effective_level,
            resistant_spell_level_increase,
        )?;
        let sorcery_points_spent = metamagic_cost
            .checked_add(fierce_spell_cost)
            .and_then(|cost| cost.checked_add(resistant_spell_cost))
            .ok_or(MagicError::MetamagicCostOverflow)?;
        let resource = if sorcery_points_spent == 0 {
            None
        } else {
            Some(
                metamagic_resource
                    .or_else(|| self.sorcery_point_resource.clone())
                    .ok_or(MagicError::MissingSorceryPointResource)?,
            )
        };
        Ok((resource, sorcery_points_spent, fierce_effective_level))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the cast access gate checks one normalized intent before any resource event"
    )]
    fn validate_cast_access(
        &self,
        state: &CharacterSpellcasting,
        spell: &SpellDefinition,
        spell_id: &ContentId,
        character_level: u8,
        ritual: bool,
        slot_level: Option<u8>,
        free_cast_resource: Option<&ContentId>,
        metamagic_options: &[ContentId],
        fierce_spell_level_increase: u8,
        resistant_spell_level_increase: u8,
    ) -> Result<(), MagicError> {
        if !state.known_spells.contains(spell_id) {
            return Err(MagicError::SpellNotKnown(spell_id.clone()));
        }
        if ritual
            && (spell.level == 0
                || !spell.ritual
                || slot_level.is_some()
                || free_cast_resource.is_some()
                || !metamagic_options.is_empty()
                || fierce_spell_level_increase > 0
                || resistant_spell_level_increase > 0)
        {
            return Err(MagicError::RitualNotAllowed);
        }
        if spell.level > 0
            && matches!(self.preparation, SpellPreparation::Prepared { .. })
            && !state.prepared_spells.contains(spell_id)
            && !self.always_prepared_spells.contains(spell_id)
        {
            return Err(MagicError::SpellNotPrepared(spell_id.clone()));
        }
        if character_level == 0 {
            return Err(MagicError::InvalidCharacterLevel);
        }
        if spell.level == 0
            && let Some(selected_slot) = slot_level
        {
            if !spell.casting.cantrip_slot_upcast {
                return Err(MagicError::CantripDoesNotUseSlots);
            }
            if !(1..=self.maximum_spell_level).contains(&selected_slot) {
                return Err(MagicError::InvalidSlotLevel {
                    spell_level: 1,
                    slot_level: selected_slot,
                    maximum: self.maximum_spell_level,
                });
            }
        }
        Ok(())
    }

    fn apply_metamagic_transformations(
        &self,
        option_ids: &[ContentId],
        casting_time: crate::SpellCastingTime,
        effects: &mut [SpellEffect],
    ) -> Result<(bool, bool), MagicError> {
        let mut heightened_first_save = false;
        let mut quickened_spell = false;
        for option_id in option_ids {
            let option = self
                .metamagic_options
                .get(option_id)
                .ok_or_else(|| MagicError::MetamagicOptionUnavailable(option_id.clone()))?;
            for transformation in &option.transformations {
                if !apply_metamagic_transformation(
                    *transformation,
                    effects,
                    &mut heightened_first_save,
                    &mut quickened_spell,
                ) {
                    return Err(MagicError::MetamagicOptionInapplicable(option_id.clone()));
                }
                if matches!(*transformation, MetamagicTransformation::QuickenedSpell)
                    && casting_time != crate::SpellCastingTime::Action
                {
                    return Err(MagicError::QuickenedSpellRequiresActionCastingTime);
                }
            }
        }
        Ok((heightened_first_save, quickened_spell))
    }
}
