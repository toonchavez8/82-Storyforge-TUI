use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CampaignCondition, CampaignProgress, CompanionStatus, ContentId, FactionRules, GameState,
};

/// Authored text displayed after an ending is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Epilogue {
    /// Stable identifier for the passage.
    pub id: ContentId,
    /// Player-facing passage.
    pub text: String,
}

/// A passage selected for one companion's recorded status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionEpilogueVariant {
    /// Status required for this passage.
    pub status: CompanionStatus,
    /// Passage to display.
    pub epilogue: Epilogue,
}

/// Companion passages with a fallback for an untracked companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionEpilogue {
    /// Companion whose status is inspected.
    pub actor: ContentId,
    /// Status-specific passages.
    #[serde(default)]
    pub variants: Vec<CompanionEpilogueVariant>,
    /// Passage used when no status matches.
    pub fallback: Epilogue,
}

/// An inclusive faction reputation range and its passage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionEpilogueVariant {
    /// Lowest matching reputation.
    pub minimum: i16,
    /// Highest matching reputation.
    pub maximum: i16,
    /// Passage to display.
    pub epilogue: Epilogue,
}

/// Faction passages selected from the reputation ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionEpilogue {
    /// Faction whose reputation is inspected.
    pub faction: ContentId,
    /// Nonoverlapping reputation ranges.
    #[serde(default)]
    pub variants: Vec<FactionEpilogueVariant>,
    /// Passage used when no range matches.
    pub fallback: Epilogue,
}

/// An outcome that can be selected at an authored final decision scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndingDefinition {
    /// Stable ending identifier.
    pub id: ContentId,
    /// Name shown in the final decision menu.
    pub title: String,
    /// Outcomes in the same family compete by priority.
    pub family: ContentId,
    /// Higher values take precedence within the family.
    pub priority: i16,
    /// Scene where endings may be evaluated.
    pub scene: ContentId,
    /// Conditions that must all hold.
    #[serde(default)]
    pub eligible_when: Vec<CampaignCondition>,
    /// Scene entered after selection.
    pub final_scene: ContentId,
    /// Passage describing the world.
    pub world_epilogue: Epilogue,
    /// Companion passages.
    #[serde(default)]
    pub companion_epilogues: Vec<CompanionEpilogue>,
    /// Faction passages.
    #[serde(default)]
    pub faction_epilogues: Vec<FactionEpilogue>,
}

/// The passages resolved when an ending was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedEnding {
    /// Chosen ending.
    pub ending: ContentId,
    /// World passage at the time of selection.
    pub world: Epilogue,
    /// Companion passages keyed by actor.
    pub companions: BTreeMap<ContentId, Epilogue>,
    /// Faction passages keyed by faction.
    pub factions: BTreeMap<ContentId, Epilogue>,
}

pub(crate) fn validate_endings(endings: &[EndingDefinition]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut priorities = BTreeSet::new();
    for ending in endings {
        if !ids.insert(&ending.id)
            || !priorities.insert((&ending.family, ending.priority))
            || ending.title.trim().is_empty()
            || ending.world_epilogue.text.trim().is_empty()
        {
            return Err(format!("invalid or ambiguous ending `{}`", ending.id));
        }
        let mut actors = BTreeSet::new();
        for entry in &ending.companion_epilogues {
            let mut statuses = Vec::new();
            if !actors.insert(&entry.actor)
                || entry.fallback.text.trim().is_empty()
                || entry.variants.iter().any(|variant| {
                    let duplicate = statuses.contains(&variant.status);
                    statuses.push(variant.status);
                    duplicate || variant.epilogue.text.trim().is_empty()
                })
            {
                return Err(format!("invalid companion epilogue in `{}`", ending.id));
            }
        }
        let mut factions = BTreeSet::new();
        for entry in &ending.faction_epilogues {
            let mut ranges: Vec<_> = entry.variants.iter().collect();
            ranges.sort_by_key(|range| range.minimum);
            if !factions.insert(&entry.faction)
                || entry.fallback.text.trim().is_empty()
                || ranges.iter().any(|range| {
                    range.minimum > range.maximum || range.epilogue.text.trim().is_empty()
                })
                || ranges
                    .windows(2)
                    .any(|pair| pair[0].maximum >= pair[1].minimum)
            {
                return Err(format!("invalid faction epilogue in `{}`", ending.id));
            }
        }
    }
    Ok(())
}

pub(crate) fn candidates(
    endings: &[EndingDefinition],
    state: &GameState,
    progress: &CampaignProgress,
) -> Vec<ContentId> {
    let mut families: BTreeMap<&ContentId, &EndingDefinition> = BTreeMap::new();
    for ending in endings.iter().filter(|ending| {
        ending.scene == state.active_scene
            && ending.eligible_when.iter().all(|condition| {
                crate::campaign_progress::condition_met(state, progress, condition)
            })
    }) {
        let selected = families.entry(&ending.family).or_insert(ending);
        if ending.priority > selected.priority {
            *selected = ending;
        }
    }
    families.values().map(|ending| ending.id.clone()).collect()
}

pub(crate) fn resolve(ending: &EndingDefinition, state: &GameState) -> ResolvedEnding {
    let companions = ending
        .companion_epilogues
        .iter()
        .map(|entry| {
            let passage = state
                .companions
                .records
                .get(&entry.actor)
                .and_then(|record| entry.variants.iter().find(|v| v.status == record.status))
                .map_or(&entry.fallback, |variant| &variant.epilogue);
            (entry.actor.clone(), passage.clone())
        })
        .collect();
    let factions = ending
        .faction_epilogues
        .iter()
        .map(|entry| {
            let reputation = FactionRules::reputation(state, &entry.faction);
            let passage = entry
                .variants
                .iter()
                .find(|v| (v.minimum..=v.maximum).contains(&reputation))
                .map_or(&entry.fallback, |variant| &variant.epilogue);
            (entry.faction.clone(), passage.clone())
        })
        .collect();
    ResolvedEnding {
        ending: ending.id.clone(),
        world: ending.world_epilogue.clone(),
        companions,
        factions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CampaignDefinition, CampaignRules};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn passage(name: &str) -> Epilogue {
        Epilogue {
            id: id(name),
            text: name.into(),
        }
    }

    fn ending(name: &str, family: &str, priority: i16) -> EndingDefinition {
        EndingDefinition {
            id: id(name),
            title: name.into(),
            family: id(family),
            priority,
            scene: id("test.scene.final"),
            eligible_when: Vec::new(),
            final_scene: id("test.scene.epilogue"),
            world_epilogue: passage("test.world"),
            companion_epilogues: vec![CompanionEpilogue {
                actor: id("test.actor"),
                variants: vec![CompanionEpilogueVariant {
                    status: CompanionStatus::Active,
                    epilogue: passage("test.active"),
                }],
                fallback: passage("test.untracked"),
            }],
            faction_epilogues: vec![FactionEpilogue {
                faction: id("test.faction"),
                variants: vec![FactionEpilogueVariant {
                    minimum: 1,
                    maximum: 10,
                    epilogue: passage("test.friendly"),
                }],
                fallback: passage("test.neutral"),
            }],
        }
    }

    #[test]
    fn selects_highest_eligible_priority_in_stable_family_order() {
        let mut endings = vec![
            ending("test.ending.low", "test.family.a", 1),
            ending("test.ending.high", "test.family.a", 2),
            ending("test.ending.other", "test.family.b", 1),
            ending("test.ending.third", "test.family.c", 1),
        ];
        endings[1]
            .eligible_when
            .push(CampaignCondition::FlagAtLeast {
                key: "allied".into(),
                value: 1,
            });
        let rules = CampaignRules::new(CampaignDefinition {
            arcs: vec![crate::CampaignArc {
                id: id("test.arc"),
                title: "Final".into(),
                minimum_level: 1,
                maximum_level: 20,
                entry_scene: id("test.scene.final"),
                world_phase: id("test.phase"),
                location_packs: Vec::new(),
                safe_scenes: Vec::new(),
                complete_when: Vec::new(),
                enter_when: Vec::new(),
                faction_variants: Vec::new(),
            }],
            endings: endings.clone(),
            ..CampaignDefinition::default()
        })
        .unwrap();
        let mut state = GameState::new(id("test.scene.final"));
        rules.initialize(&mut state);
        let progress = state.campaign.as_ref().unwrap();
        assert_eq!(
            candidates(&endings, &state, progress)[0],
            id("test.ending.low")
        );
        state.flags.insert("allied".into(), 1);
        let progress = state.campaign.as_ref().unwrap();
        assert_eq!(
            candidates(&endings, &state, progress),
            vec![
                id("test.ending.high"),
                id("test.ending.other"),
                id("test.ending.third")
            ]
        );
        let resolved = resolve(&endings[1], &state);
        assert_eq!(
            resolved.companions[&id("test.actor")].id,
            id("test.untracked")
        );
        assert_eq!(
            resolved.factions[&id("test.faction")].id,
            id("test.neutral")
        );
    }

    #[test]
    fn rejects_ambiguous_priorities_and_overlapping_epilogues() {
        let first = ending("test.ending.first", "test.family", 1);
        let second = ending("test.ending.second", "test.family", 1);
        assert!(validate_endings(&[first.clone(), second]).is_err());
        let mut invalid = first.clone();
        invalid.companion_epilogues[0].fallback.text.clear();
        assert!(validate_endings(&[invalid]).is_err());
        let mut invalid = first;
        invalid.faction_epilogues[0]
            .variants
            .push(FactionEpilogueVariant {
                minimum: 10,
                maximum: 20,
                epilogue: passage("test.overlap"),
            });
        assert!(validate_endings(&[invalid]).is_err());
    }
}
