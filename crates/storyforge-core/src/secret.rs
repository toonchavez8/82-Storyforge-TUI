use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AbilityCheckDefinition, ContentId, DiceRoll, GameState, RelationshipRules, SceneCondition,
    scene_condition_matches_with_relationships,
};

/// Confidence attached to a piece of testimony in the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SecretConfidence {
    /// Unverified hearsay.
    Rumor,
    /// An incomplete account.
    Partial,
    /// A credible account awaiting confirmation.
    Credible,
    /// A confirmed account.
    Confirmed,
}

/// What an authored source knows about a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecretKnowledge {
    /// The source knows the information.
    Knows,
    /// The source suspects the information.
    Suspects,
    /// The source denies the information.
    Denies,
    /// The source has forgotten it and cannot provide testimony.
    Forgotten,
}

/// An immutable secret identifier and its journal title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretDefinition {
    /// Stable content identifier.
    pub id: ContentId,
    /// Title shown after testimony is recorded.
    pub title: String,
}

/// One scene-bound opportunity to gather information from an NPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretSource {
    /// Stable identifier for this investigation.
    pub id: ContentId,
    /// Secret being investigated.
    pub secret: ContentId,
    /// Actor providing testimony.
    pub actor: ContentId,
    /// Scene where the source is available.
    pub scene: ContentId,
    /// Player-facing investigation label.
    pub label: String,
    /// Source's knowledge of the subject.
    pub knowledge: SecretKnowledge,
    /// Confidence when the investigation succeeds.
    pub confidence: SecretConfidence,
    /// Testimony shown on success.
    pub testimony: String,
    /// Optional conditions for this opportunity.
    #[serde(default)]
    pub when: Vec<SceneCondition>,
    /// Optional ruleset-aware ability check.
    #[serde(default)]
    pub check: Option<AbilityCheckDefinition>,
    /// Optional lower-confidence testimony recorded when the check fails.
    #[serde(default)]
    pub failure: Option<SecretTestimony>,
}

/// Testimony available after an unsuccessful investigation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretTestimony {
    /// Confidence in this account.
    pub confidence: SecretConfidence,
    /// Player-facing account.
    pub testimony: String,
}

/// One source's account, retained independently of other accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretJournalEntry {
    /// Secret being discussed.
    pub secret: ContentId,
    /// Investigation that produced the account.
    pub source: ContentId,
    /// Actor who provided the account.
    pub actor: ContentId,
    /// The source's knowledge or position.
    pub knowledge: SecretKnowledge,
    /// Confidence in the account.
    pub confidence: SecretConfidence,
    /// Authored account text.
    pub testimony: String,
}

/// Saved investigation history and journal accounts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretState {
    /// Investigations already attempted, including unsuccessful ones.
    pub attempted: BTreeSet<ContentId>,
    /// Accounts in discovery order.
    pub entries: Vec<SecretJournalEntry>,
}

impl SecretState {
    /// Whether the save has any investigation history.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.attempted.is_empty() && self.entries.is_empty()
    }
}

/// A replayable investigation, including its optional check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretEvent {
    /// Investigation attempted.
    pub source: ContentId,
    /// Check roll, when required.
    pub roll: Option<DiceRoll>,
    /// Position of the stored roll used for this check, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foresight_index: Option<usize>,
    /// Whether the check succeeded, or no check was required.
    pub success: bool,
    /// Account recorded, if any.
    pub entry: Option<SecretJournalEntry>,
}

/// Validated secret definitions and investigation opportunities.
#[derive(Debug, Clone, Default)]
pub struct SecretRules {
    definitions: BTreeMap<ContentId, SecretDefinition>,
    sources: BTreeMap<ContentId, SecretSource>,
}

impl SecretRules {
    /// Validates secret definitions and their actor references.
    ///
    /// # Errors
    /// Returns a diagnostic for duplicate IDs, invalid confidence, or missing references.
    pub fn new(
        definitions: Vec<SecretDefinition>,
        sources: Vec<SecretSource>,
        relationships: &RelationshipRules,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        for definition in definitions {
            let id = definition.id.clone();
            if definition.title.trim().is_empty()
                || rules.definitions.insert(id.clone(), definition).is_some()
            {
                return Err(format!("invalid or duplicate secret `{id}`"));
            }
        }
        for source in sources {
            let maximum = match source.knowledge {
                SecretKnowledge::Knows => SecretConfidence::Confirmed,
                SecretKnowledge::Suspects | SecretKnowledge::Denies => SecretConfidence::Partial,
                SecretKnowledge::Forgotten => SecretConfidence::Rumor,
            };
            if !rules.definitions.contains_key(&source.secret)
                || relationships.actor(&source.actor).is_none()
                || source.label.trim().is_empty()
                || source.testimony.trim().is_empty()
                || source.confidence > maximum
                || source.check.as_ref().is_some_and(|check| {
                    check.dc == 0
                        || check.dc > 30
                        || check.success_target.is_some()
                        || check.failure_target.is_some()
                })
                || source.failure.as_ref().is_some_and(|failure| {
                    failure.testimony.trim().is_empty() || failure.confidence > source.confidence
                })
            {
                return Err(format!("invalid secret source `{}`", source.id));
            }
            let id = source.id.clone();
            if rules.sources.insert(id.clone(), source).is_some() {
                return Err(format!("duplicate secret source `{id}`"));
            }
        }
        Ok(rules)
    }

    /// Looks up a secret's title after an account has been recorded.
    #[must_use]
    pub fn definition(&self, id: &ContentId) -> Option<&SecretDefinition> {
        self.definitions.get(id)
    }

    /// Iterates investigation sources in stable ID order.
    pub fn sources(&self) -> impl Iterator<Item = &SecretSource> {
        self.sources.values()
    }

    /// Returns a source if the player can investigate it now.
    ///
    /// # Errors
    /// Returns why the opportunity is unavailable.
    pub fn available(
        &self,
        state: &GameState,
        relationships: &RelationshipRules,
        source: &ContentId,
    ) -> Result<&SecretSource, String> {
        let source = self.sources.get(source).ok_or("unknown secret source")?;
        if state.active_scene != source.scene
            || state.secrets.attempted.contains(&source.id)
            || source.knowledge == SecretKnowledge::Forgotten
            || !source.when.iter().all(|condition| {
                scene_condition_matches_with_relationships(state, condition, relationships)
            })
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("this investigation is unavailable".into());
        }
        Ok(source)
    }

    pub(crate) fn event(
        source: &SecretSource,
        roll: Option<DiceRoll>,
        foresight_index: Option<usize>,
        success: bool,
    ) -> SecretEvent {
        let testimony = if success {
            Some((source.confidence, source.testimony.as_str()))
        } else {
            source
                .failure
                .as_ref()
                .map(|failure| (failure.confidence, failure.testimony.as_str()))
        };
        let entry = testimony.map(|(confidence, testimony)| SecretJournalEntry {
            secret: source.secret.clone(),
            source: source.id.clone(),
            actor: source.actor.clone(),
            knowledge: source.knowledge,
            confidence,
            testimony: testimony.into(),
        });
        SecretEvent {
            source: source.id.clone(),
            roll,
            foresight_index,
            success,
            entry,
        }
    }

    pub(crate) fn apply(state: &mut GameState, event: &SecretEvent) {
        state.secrets.attempted.insert(event.source.clone());
        if let Some(entry) = &event.entry {
            state.secrets.entries.push(entry.clone());
        }
        if let Some(index) = event.foresight_index {
            state.foresight_rolls.remove(index);
            // Foresight replaces the d20 while condition bonus dice still roll.
            if let Some(roll) = &event.roll {
                state.rng_counter = state.rng_counter.saturating_add(
                    u64::try_from(roll.dice.len().saturating_sub(1)).unwrap_or(u64::MAX),
                );
            }
        } else if let Some(roll) = &event.roll {
            state.rng_counter = state
                .rng_counter
                .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
        }
    }
}
