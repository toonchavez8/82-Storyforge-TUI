//! Validate companion definitions and expose catalog lookups.

use super::{CompanionApproval, CompanionDefinition, CompanionRules, CompanionTactic};
use crate::{ContentId, DiceRollRequest, RelationshipRules};

impl CompanionRules {
    /// Validates companion capabilities and references to relationship actions.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid definitions or duplicate IDs.
    pub fn new(
        definitions: Vec<CompanionDefinition>,
        approvals: Vec<CompanionApproval>,
        relationships: &RelationshipRules,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        for definition in definitions {
            let supports = |tactic: CompanionTactic| match tactic {
                CompanionTactic::ProtectPlayer | CompanionTactic::Support => {
                    definition.aid.is_some()
                }
                CompanionTactic::FocusTarget | CompanionTactic::AvoidLethalForce => {
                    definition.strike.is_some()
                }
                CompanionTactic::ConserveSpellSlots => {
                    definition.strike.is_some()
                        && definition
                            .aid
                            .as_ref()
                            .is_some_and(|aid| aid.slot_level.is_some())
                }
                CompanionTactic::PursueObjective => {
                    definition.movement_feet > 0 || definition.strike.is_some()
                }
            };
            let valid_dice = |request: &DiceRollRequest| {
                request.is_valid()
                    && (-1000..=1000).contains(&request.modifier)
                    && request
                        .dice
                        .iter()
                        .map(|group| u64::from(group.count) * u64::from(group.sides))
                        .fold(0_u64, u64::saturating_add)
                        <= 15_000
            };
            if relationships.actor(&definition.actor).is_none()
                || definition.movement_feet > 120
                || !(-5..=5).contains(&definition.loyalty)
                || definition.stress > 100
                || !definition.tactics.contains(&definition.tactic)
                || definition.tactics.iter().any(|tactic| !supports(*tactic))
                || definition.strike.as_ref().is_some_and(|strike| {
                    strike.range_feet == 0
                        || !(-100..=100).contains(&strike.attack_bonus)
                        || !valid_dice(&strike.damage)
                })
                || definition.aid.as_ref().is_some_and(|aid| {
                    !valid_dice(&aid.healing)
                        || aid.slot_level.is_some_and(|level| {
                            !(1..=9).contains(&level)
                                || definition
                                    .spellcasting
                                    .slots
                                    .get(&level)
                                    .is_none_or(|slot| {
                                        slot.maximum <= 0
                                            || slot.current < 0
                                            || slot.current > slot.maximum
                                    })
                        })
                })
                || definition.departure.as_ref().is_some_and(|policy| {
                    !(-5..=5).contains(&policy.loyalty_at_most)
                        || policy.stress_at_least.is_some_and(|stress| stress > 100)
                        || (policy.required_memory.is_none()
                            && policy.required_quest.is_none()
                            && policy.when.is_empty())
                })
            {
                return Err(format!("invalid companion `{}`", definition.actor));
            }
            let actor = definition.actor.clone();
            if rules
                .definitions
                .insert(actor.clone(), definition)
                .is_some()
            {
                return Err(format!("duplicate companion `{actor}`"));
            }
        }
        for approval in approvals {
            let Some(action) = relationships
                .actions()
                .find(|action| action.id == approval.action)
            else {
                return Err(format!("unknown approval action `{}`", approval.action));
            };
            if !rules.definitions.contains_key(&action.actor)
                || !(-10..=10).contains(&approval.loyalty)
                || !(-100..=100).contains(&approval.stress)
                || (approval.loyalty == 0 && approval.stress == 0)
            {
                return Err(format!("invalid approval action `{}`", approval.action));
            }
            let id = approval.action.clone();
            if rules.approvals.insert(id.clone(), approval).is_some() {
                return Err(format!("duplicate approval action `{id}`"));
            }
        }
        Ok(rules)
    }

    /// Iterates companion definitions in actor ID order.
    pub fn definitions(&self) -> impl Iterator<Item = &CompanionDefinition> {
        self.definitions.values()
    }

    /// Looks up a companion definition.
    #[must_use]
    pub fn definition(&self, actor: &ContentId) -> Option<&CompanionDefinition> {
        self.definitions.get(actor)
    }

    /// Whether an interaction must be resolved through companion approval.
    #[must_use]
    pub fn is_approval(&self, action: &ContentId) -> bool {
        self.approvals.contains_key(action)
    }
}
