use serde::{Deserialize, Serialize};

use crate::{CharacterAggregate, CombatState, CombatTarget, ContentId, RulesetCatalog};

/// An encounter-authorized counter that can be prepared with an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterDefinition {
    /// Stable counter tag.
    pub id: ContentId,
    /// Name displayed in the action menu.
    pub title: String,
    /// Spells this counter can interrupt.
    pub spells: Vec<ContentId>,
    /// Ruleset ability used for the counter check.
    pub ability: ContentId,
    /// Difficulty of the check.
    pub difficulty: u8,
    /// Optional feature the character must possess.
    pub required_feature: Option<ContentId>,
}

impl CounterDefinition {
    /// Whether this character knows the counter's required feature.
    #[must_use]
    pub fn known_by(&self, character: Option<&CharacterAggregate>) -> bool {
        self.required_feature
            .as_ref()
            .is_none_or(|id| character.is_some_and(|character| character.features.contains(id)))
    }

    pub(crate) fn valid_for(&self, rules: &RulesetCatalog) -> bool {
        !self.title.trim().is_empty()
            && (1..=30).contains(&self.difficulty)
            && !self.spells.is_empty()
            && self
                .spells
                .iter()
                .all(|id| rules.spells.iter().any(|spell| spell.id == *id))
            && rules
                .abilities
                .iter()
                .any(|ability| ability.id == self.ability)
            && self
                .required_feature
                .as_ref()
                .is_none_or(|id| rules.features.iter().any(|feature| feature.id == *id))
    }
}

impl CombatState {
    /// Returns the encounter's authored counters in display order.
    #[must_use]
    pub fn counters(&self) -> &[CounterDefinition] {
        self.setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .map_or(&[], |tactics| tactics.counters.as_slice())
    }

    /// Returns the prepared counter if it matches the pending spell.
    #[must_use]
    pub fn pending_counter(&self) -> Option<&CounterDefinition> {
        if self.player_reaction_used {
            return None;
        }
        let pending = self.pending_enemy_spell.as_ref()?;
        if self.setup.enemy_spell_action.as_deref() != Some(&pending.action)
            || !pending.action.has_valid_setup()
            || pending
                .casting_save
                .as_ref()
                .is_some_and(|save| !save.success)
            || !(pending
                .action
                .directly_targeted
                .contains(&CombatTarget::Player)
                || pending.action.area_targets.contains(&CombatTarget::Player))
        {
            return None;
        }
        let spell = &pending.action.spell;
        let id = self.prepared_counter.as_ref()?;
        self.counters()
            .iter()
            .find(|counter| counter.id == *id && counter.spells.contains(spell))
    }
}
