use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState};

/// Distances and barrier thresholds for a concentration-based magic sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicSenseProfile {
    /// Maximum distance to a magical source.
    pub range_feet: u16,
    /// Stone thickness that blocks the sense.
    pub stone_inches: u16,
    /// Common metal thickness that blocks the sense.
    pub metal_inches: u16,
    /// Combined wood and dirt thickness that blocks the sense.
    pub wood_or_dirt_inches: u16,
}

impl MagicSenseProfile {
    /// Whether every threshold is usable.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.range_feet > 0
            && self.stone_inches > 0
            && self.metal_inches > 0
            && self.wood_or_dirt_inches > 0
    }

    /// Whether a source is within range and its barriers permit sensing.
    #[must_use]
    pub fn senses(self, source: &MagicSource) -> bool {
        if !self.is_valid() || !source.is_valid() || source.distance_feet > self.range_feet {
            return false;
        }
        let mut stone = 0_u32;
        let mut metal = 0_u32;
        let mut wood_or_dirt = 0_u32;
        for barrier in &source.barriers {
            let thickness = u32::from(barrier.thickness_inches);
            match barrier.material {
                MagicBarrierMaterial::Stone => stone = stone.saturating_add(thickness),
                MagicBarrierMaterial::CommonMetal => metal = metal.saturating_add(thickness),
                MagicBarrierMaterial::Wood | MagicBarrierMaterial::Dirt => {
                    wood_or_dirt = wood_or_dirt.saturating_add(thickness);
                }
            }
        }
        stone < u32::from(self.stone_inches)
            && metal < u32::from(self.metal_inches)
            && wood_or_dirt < u32::from(self.wood_or_dirt_inches)
    }
}

/// Materials whose thickness can block a magic sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicBarrierMaterial {
    /// Stone.
    Stone,
    /// Common metal.
    CommonMetal,
    /// Wood.
    Wood,
    /// Dirt.
    Dirt,
}

/// One barrier between the observer and a magical source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicBarrier {
    /// Material of the barrier.
    pub material: MagicBarrierMaterial,
    /// Thickness along the line to the source.
    pub thickness_inches: u16,
}

/// A magical creature or object at an authored scene-relative position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicSource {
    /// Stable identity within the scene.
    pub id: ContentId,
    /// Name shown when the source's aura is inspected.
    pub name: String,
    /// Distance from the observer in feet.
    pub distance_feet: u16,
    /// Whether the source is visible to the observer.
    pub visible: bool,
    /// School revealed by an aura, when one exists.
    pub school: Option<String>,
    /// Intervening barriers.
    #[serde(default)]
    pub barriers: Vec<MagicBarrier>,
}

impl MagicSource {
    /// Whether the authored source has a usable identity and description.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self
                .school
                .as_ref()
                .is_none_or(|school| !school.trim().is_empty())
            && self
                .barriers
                .iter()
                .all(|barrier| barrier.thickness_inches > 0)
    }
}

/// A scene-local magic sense maintained through concentration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicSenseState {
    /// Scene in which the sense was established.
    pub scene: ContentId,
    /// Sources that passed the range and barrier checks.
    pub sources: Vec<MagicSource>,
    /// Visible sources whose auras the player inspected.
    pub inspected: BTreeSet<ContentId>,
}

impl MagicSenseState {
    /// Whether an aura can be inspected.
    #[must_use]
    pub fn can_inspect(&self, source: &ContentId) -> bool {
        self.sources
            .iter()
            .any(|entry| &entry.id == source && entry.visible)
    }

    /// Returns the visible sources whose auras have been inspected.
    pub fn inspected_sources(&self) -> impl Iterator<Item = &MagicSource> {
        self.sources
            .iter()
            .filter(|source| self.inspected.contains(&source.id))
    }
}

pub(crate) fn sense_profile(
    state: &GameState,
    ruleset: &crate::RulesetCatalog,
) -> Option<MagicSenseProfile> {
    let character = state.character.as_ref()?;
    ruleset
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::SenseMagic { profile } if profile.is_valid() => Some(*profile),
            _ => None,
        })
        .max_by_key(|profile| profile.range_feet)
}

pub(crate) fn can_sense(state: &GameState, ruleset: &crate::RulesetCatalog) -> bool {
    sense_profile(state, ruleset).is_some()
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && state
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_none())
        && state
            .combat
            .as_ref()
            .is_none_or(|combat| combat.outcome.is_some())
}

pub(crate) fn valid_sources(sources: &[MagicSource]) -> bool {
    let mut ids = BTreeSet::new();
    sources
        .iter()
        .all(|source| source.is_valid() && ids.insert(&source.id))
}

pub(crate) fn start(
    state: &GameState,
    ruleset: &crate::RulesetCatalog,
    sources: &[MagicSource],
) -> Result<MagicSenseState, String> {
    let profile = sense_profile(state, ruleset)
        .filter(|_| can_sense(state, ruleset))
        .ok_or("magic sensing requires an active feature and a safe scene")?;
    if !valid_sources(sources) {
        return Err("the authored magic sources are invalid".into());
    }
    Ok(MagicSenseState {
        scene: state.active_scene.clone(),
        sources: sources
            .iter()
            .filter(|source| profile.senses(source))
            .cloned()
            .collect(),
        inspected: BTreeSet::new(),
    })
}

pub(crate) fn valid_start(
    state: &GameState,
    ruleset: &crate::RulesetCatalog,
    sense: &MagicSenseState,
) -> bool {
    can_sense(state, ruleset)
        && sense.scene == state.active_scene
        && sense.inspected.is_empty()
        && valid_sources(&sense.sources)
        && sense_profile(state, ruleset)
            .is_some_and(|profile| sense.sources.iter().all(|source| profile.senses(source)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Ability, AbilityScores, AtomicEffect, CastingStyle, CharacterAggregate, FeatureDefinition,
        GameEvent, InventoryRules, LootRules, MagicRules, PlayerCharacter, RulesetCatalog,
        SpellPreparation, SpellSlotState, SpellcastingState, WorldState,
        apply_events_with_magic_rules,
    };

    fn id(name: &str) -> ContentId {
        ContentId::new(name).unwrap()
    }

    fn profile() -> MagicSenseProfile {
        MagicSenseProfile {
            range_feet: 30,
            stone_inches: 12,
            metal_inches: 1,
            wood_or_dirt_inches: 36,
        }
    }

    fn source() -> MagicSource {
        MagicSource {
            id: id("test.magic.lantern"),
            name: "Lantern".into(),
            distance_feet: 30,
            visible: true,
            school: Some("Charms".into()),
            barriers: vec![],
        }
    }

    fn fixture() -> (GameState, RulesetCatalog) {
        let feature = id("test.feature.sense");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Sense".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::SenseMagic { profile: profile() }],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.features.insert(feature);
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        state.world = Some(WorldState::new(id("test.location"), true, vec![]));
        state.player_character = Some(PlayerCharacter {
            name: "Test".into(),
            pronouns: "they".into(),
            level: 1,
            experience: 0,
            abilities: AbilityScores::point_buy_default(),
            background: id("test.background"),
            casting_style: CastingStyle::Intellect,
            study_interest: id("test.study"),
            affiliation: id("test.affiliation"),
            equipment_package: id("test.equipment"),
            wand: id("test.wand"),
            companion: id("test.companion"),
            traits: vec![],
            skill_proficiencies: vec![],
            hp: 10,
            spellcasting: SpellcastingState {
                casting_ability: Ability::Intelligence,
                known_cantrips: vec![],
                known_spells: vec![],
                prepared_spells: vec![],
                slots: [SpellSlotState {
                    remaining: 0,
                    maximum: 0,
                }; 9],
            },
        });
        (state, catalog)
    }

    #[test]
    fn range_and_combined_barriers_use_inclusive_blocking_thresholds() {
        let mut source = source();
        assert!(profile().senses(&source));
        source.distance_feet = 31;
        assert!(!profile().senses(&source));
        source.distance_feet = 10;
        for (material, thickness) in [
            (MagicBarrierMaterial::Stone, 12),
            (MagicBarrierMaterial::CommonMetal, 1),
            (MagicBarrierMaterial::Wood, 36),
            (MagicBarrierMaterial::Dirt, 36),
        ] {
            source.barriers = vec![MagicBarrier {
                material,
                thickness_inches: thickness,
            }];
            assert!(!profile().senses(&source));
        }
        source.barriers = vec![
            MagicBarrier {
                material: MagicBarrierMaterial::Wood,
                thickness_inches: 20,
            },
            MagicBarrier {
                material: MagicBarrierMaterial::Dirt,
                thickness_inches: 15,
            },
        ];
        assert!(profile().senses(&source));
        source.barriers[1].thickness_inches = 16;
        assert!(!profile().senses(&source));
    }

    #[test]
    fn sense_filters_sources_and_requires_feature_and_valid_authorship() {
        let (mut state, catalog) = fixture();
        let visible = source();
        let mut hidden = visible.clone();
        hidden.id = id("test.magic.hidden");
        hidden.visible = false;
        let mut distant = visible.clone();
        distant.id = id("test.magic.distant");
        distant.distance_feet = 31;
        let sense = start(
            &state,
            &catalog,
            &[visible.clone(), hidden.clone(), distant],
        )
        .unwrap();
        assert_eq!(sense.sources, vec![visible.clone(), hidden.clone()]);
        assert!(sense.can_inspect(&visible.id));
        assert!(!sense.can_inspect(&hidden.id));
        assert!(start(&state, &catalog, &[visible.clone(), visible]).is_err());
        state.character.as_mut().unwrap().features.clear();
        assert!(start(&state, &catalog, &[]).is_err());
    }

    #[test]
    fn replay_validates_sense_and_inspection_and_ends_on_scene_change() {
        let (mut state, catalog) = fixture();
        let source = source();
        let sense = start(&state, &catalog, std::slice::from_ref(&source)).unwrap();
        let magic = MagicRules::new(0, SpellPreparation::KnownSpells).unwrap();
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            apply_events_with_magic_rules(
                state,
                events,
                &InventoryRules::default(),
                &LootRules::default(),
                &catalog,
                &magic,
            );
        };
        let choice = || GameEvent::SceneChoiceResolved {
            choice_id: "test".into(),
        };
        let mut forged = sense.clone();
        forged.sources[0].distance_feet = 31;
        replay(
            &mut state,
            &[
                choice(),
                GameEvent::MagicSenseStarted {
                    sense: Box::new(forged),
                },
            ],
        );
        assert!(state.magic_sense.is_none());
        replay(
            &mut state,
            &[
                choice(),
                GameEvent::MagicSenseStarted {
                    sense: Box::new(sense),
                },
            ],
        );
        assert!(state.magic_sense.is_some());
        replay(
            &mut state,
            &[GameEvent::MagicAuraInspected {
                source: source.id.clone(),
            }],
        );
        assert!(state.magic_sense.as_ref().unwrap().inspected.is_empty());
        replay(
            &mut state,
            &[
                choice(),
                GameEvent::MagicAuraInspected {
                    source: source.id.clone(),
                },
            ],
        );
        let saved: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert!(
            saved
                .magic_sense
                .as_ref()
                .unwrap()
                .inspected
                .contains(&source.id)
        );
        replay(
            &mut state,
            &[GameEvent::SceneEntered {
                from: id("test.scene"),
                to: id("test.next"),
            }],
        );
        assert!(state.magic_sense.is_none());
    }
}
