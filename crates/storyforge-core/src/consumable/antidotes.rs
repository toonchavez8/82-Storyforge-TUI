//! Resolve item antidotes using the active conditions on the same creature.

use crate::{CombatCondition, CombatTarget, ContentId, RulesetCatalog};

pub(super) fn counters(
    catalog: &RulesetCatalog,
    antidote: &ContentId,
    condition: &ContentId,
) -> bool {
    catalog
        .item_condition_antidotes
        .iter()
        .any(|rule| &rule.antidote == antidote && &rule.countered == condition)
}

pub(super) fn blocks(
    conditions: &[CombatCondition],
    catalog: &RulesetCatalog,
    incoming: &ContentId,
) -> bool {
    conditions.iter().any(|active| {
        active.target == CombatTarget::Player
            && active.rounds_remaining > 0
            && active.source_spell.is_none()
            && counters(catalog, &active.condition, incoming)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConditionSaveTiming, ItemConditionAntidote};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn condition(name: &str, target: CombatTarget) -> CombatCondition {
        CombatCondition {
            appearance_description: None,
            target,
            condition: id(name),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 10,
            ends_on_save: None,
            save_timing: ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        }
    }

    #[test]
    fn antidotes_only_block_matching_conditions_on_the_drinker() {
        let catalog = RulesetCatalog {
            item_condition_antidotes: vec![ItemConditionAntidote {
                antidote: id("test.condition.antidote"),
                countered: id("test.condition.effect"),
            }],
            ..RulesetCatalog::default()
        };
        let incoming = id("test.condition.effect");
        let mut active = condition("test.condition.antidote", CombatTarget::Enemy);
        assert!(!blocks(&[active.clone()], &catalog, &incoming));
        active.target = CombatTarget::Player;
        assert!(blocks(&[active.clone()], &catalog, &incoming));
        assert!(!blocks(
            &[active.clone()],
            &catalog,
            &id("test.condition.other")
        ));
        active.rounds_remaining = 0;
        assert!(!blocks(&[active], &catalog, &incoming));
    }
}
