//! Metamagic costs and casting restrictions.

use super::{BTreeMap, BTreeSet, ContentId, MagicError, MagicRules, SpellPreparation};

impl Default for MagicRules {
    fn default() -> Self {
        Self {
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            learning_window_open: false,
            preparation_window_open: false,
            spell_grants: BTreeMap::new(),
            bonus_spell_grants: BTreeMap::new(),
            always_prepared_spells: BTreeSet::new(),
            slot_progression: BTreeMap::new(),
            metamagic_options: BTreeMap::new(),
            known_metamagic: BTreeSet::new(),
            sorcery_point_resource: None,
            fierce_spell: None,
            resistant_spell: None,
            class_level: 0,
            highest_available_spell_slot_level: 9,
            quickened_spell_allows_leveled_action: false,
            tagged_spell_level_increases: BTreeMap::new(),
        }
    }
}

impl MagicRules {
    pub(super) fn resolve_fierce_spell_cost(
        &self,
        spell_level: u8,
        slot_level: Option<u8>,
        level_increase: u8,
    ) -> Result<(u8, Option<u8>), MagicError> {
        if level_increase == 0 {
            return Ok((0, None));
        }
        let profile = self
            .fierce_spell
            .as_ref()
            .filter(|profile| self.class_level >= profile.minimum_class_level)
            .ok_or(MagicError::FierceSpellUnavailable)?;
        if level_increase > profile.maximum_level_increase {
            return Err(MagicError::InvalidFierceSpellIncrease {
                requested: level_increase,
                maximum: profile.maximum_level_increase,
            });
        }
        if spell_level == 0 {
            return Err(MagicError::FierceSpellCannotModifyCantrip);
        }
        let slot_level = slot_level.ok_or(MagicError::SlotLevelRequired)?;
        let effective = slot_level.checked_add(level_increase).ok_or(
            MagicError::FierceSpellExceedsAvailableSlot {
                effective: u8::MAX,
                maximum: self.highest_available_spell_slot_level,
            },
        )?;
        if effective > self.highest_available_spell_slot_level {
            return Err(MagicError::FierceSpellExceedsAvailableSlot {
                effective,
                maximum: self.highest_available_spell_slot_level,
            });
        }
        let cost = level_increase
            .checked_mul(profile.sorcery_points_per_level)
            .ok_or(MagicError::MetamagicCostOverflow)?;
        Ok((cost, Some(effective)))
    }

    pub(super) fn resolve_resistant_spell_cost(
        &self,
        slot_level: Option<u8>,
        fierce_effective_level: Option<u8>,
        level_increase: u8,
    ) -> Result<u8, MagicError> {
        if level_increase == 0 {
            return Ok(0);
        }
        let profile = self
            .resistant_spell
            .as_ref()
            .filter(|profile| self.class_level >= profile.minimum_class_level)
            .ok_or(MagicError::ResistantSpellUnavailable)?;
        let current_level = fierce_effective_level.unwrap_or_else(|| slot_level.unwrap_or(0));
        let effective = current_level.checked_add(level_increase).ok_or(
            MagicError::ResistantSpellExceedsAvailableSlot {
                effective: u8::MAX,
                maximum: self.highest_available_spell_slot_level,
            },
        )?;
        if effective > self.highest_available_spell_slot_level {
            return Err(MagicError::ResistantSpellExceedsAvailableSlot {
                effective,
                maximum: self.highest_available_spell_slot_level,
            });
        }
        let cost = level_increase
            .checked_mul(profile.sorcery_points_per_level)
            .ok_or(MagicError::MetamagicCostOverflow)?;
        Ok(cost)
    }

    pub(super) fn resolve_metamagic(
        &self,
        selected: &[ContentId],
        spell_level: u8,
    ) -> Result<(u8, Option<ContentId>), MagicError> {
        let mut unique = BTreeSet::new();
        let mut cost = 0_u8;
        let mut rules = Vec::with_capacity(selected.len());
        for option_id in selected {
            if !unique.insert(option_id) {
                return Err(MagicError::MetamagicOptionRepeated(option_id.clone()));
            }
            if !self.known_metamagic.contains(option_id) {
                return Err(MagicError::MetamagicOptionNotKnown(option_id.clone()));
            }
            let option_rules = self
                .metamagic_options
                .get(option_id)
                .ok_or_else(|| MagicError::MetamagicOptionUnavailable(option_id.clone()))?;
            cost = cost
                .checked_add(option_rules.cost.points_for_spell_level(spell_level))
                .ok_or(MagicError::MetamagicCostOverflow)?;
            rules.push((option_id, option_rules));
        }
        if rules.len() > 2 {
            return Err(MagicError::TooManyMetamagicOptions);
        }
        if let [(first_id, first), (second_id, second)] = rules.as_slice()
            && !first.can_combine_with(first_id, second, second_id)
        {
            return Err(MagicError::MetamagicOptionsCannotCombine {
                first: (*first_id).clone(),
                second: (*second_id).clone(),
            });
        }
        if cost > 0 && self.sorcery_point_resource.is_none() {
            return Err(MagicError::MissingSorceryPointResource);
        }
        let resource = if cost > 0 {
            self.sorcery_point_resource.clone()
        } else {
            None
        };
        Ok((cost, resource))
    }
}
