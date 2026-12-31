//! Read the active spell list, preparation policy, and available slot levels.

use super::super::{App, Result, SpellDefinition, SpellEffect, SpellPreparation};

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

impl App {
    /// Moves the highlighted spell within the known-spell list.
    pub(in crate::app) fn move_spellbook_selection(&mut self, direction: isize) {
        self.flexible_casting_draft = None;
        self.spellbook_cast_pending = false;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_multi_targets.clear();
        let count = self.spellbook_entries().len();
        if count == 0 {
            self.spellbook_selected = 0;
            return;
        }
        self.spellbook_selected = self
            .spellbook_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    pub(in crate::app) fn explain_spell_preparation(&mut self) {
        self.creation_message = match self.spellbook_preparation_policy() {
            Ok(Some(SpellPreparation::Prepared { .. })) => {
                Some("Press r to prepare spells during a long rest.".to_owned())
            }
            Ok(Some(SpellPreparation::KnownSpells)) => Some(
                "This profile uses spells known; it does not prepare spells at rest.".to_owned(),
            ),
            Ok(None) => None,
            Err(reason) => Some(format!("Spell preparation is unavailable: {reason}")),
        };
    }
}
