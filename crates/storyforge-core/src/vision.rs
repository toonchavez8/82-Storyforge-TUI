use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState, RulesetCatalog};

/// Ambient light at an observed location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AmbientLight {
    /// Bright light.
    Bright,
    /// Direct sunlight, which also provides bright light.
    DirectSunlight,
    /// Dim light.
    Dim,
    /// Darkness.
    Darkness,
}

/// How a location appears to an observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisionMode {
    /// Bright light with normal color.
    Bright,
    /// Dim light, which impairs sight-based perception.
    Dim,
    /// Darkness seen as dim light in shades of gray.
    Darkvision,
    /// The location cannot be seen.
    Unseen,
}

impl VisionMode {
    /// Resolves ambient light using the observer's darkvision range.
    #[must_use]
    pub const fn at(light: AmbientLight, distance_feet: u16, darkvision_feet: u16) -> Self {
        let within_darkvision = darkvision_feet > 0 && distance_feet <= darkvision_feet;
        match (light, within_darkvision) {
            (AmbientLight::Bright | AmbientLight::DirectSunlight, _)
            | (AmbientLight::Dim, true) => Self::Bright,
            (AmbientLight::Dim, false) => Self::Dim,
            (AmbientLight::Darkness, true) => Self::Darkvision,
            (AmbientLight::Darkness, false) => Self::Unseen,
        }
    }

    /// Whether sight-based perception is disadvantaged in this light.
    #[must_use]
    pub const fn impairs_sight_perception(self) -> bool {
        matches!(self, Self::Dim | Self::Darkvision)
    }
}

/// An authored subject that can be seen when light permits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualSubject {
    /// Stable identity in the scene.
    pub id: ContentId,
    /// Name shown when the subject is visible.
    pub name: String,
    /// Description shown when the subject is visible.
    pub description: String,
    /// Description without color information for darkvision.
    pub grayscale_description: String,
}

impl VisualSubject {
    /// Whether the subject has usable player-facing text.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && !self.description.trim().is_empty()
            && !self.grayscale_description.trim().is_empty()
    }
}

/// The information actually visible to the observer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenSubject {
    /// Stable identity in the scene.
    pub id: ContentId,
    /// Name of the visible subject.
    pub name: String,
    /// Description appropriate to the observer's vision.
    pub description: String,
}

/// The last result of looking at an authored subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualObservation {
    /// Scene where the observation occurred.
    pub scene: ContentId,
    /// Light at the subject's position.
    pub light: AmbientLight,
    /// Distance to the subject.
    pub distance_feet: u16,
    /// Appearance after applying the observer's senses.
    pub vision: VisionMode,
    /// Visible information, withheld when the subject cannot be seen.
    pub subject: Option<SeenSubject>,
}

/// Returns the longest darkvision range granted by active features.
#[must_use]
pub fn darkvision_range(state: &GameState, catalog: &RulesetCatalog) -> u16 {
    let Some(character) = &state.character else {
        return 0;
    };
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::Darkvision { range_feet } => Some(*range_feet),
            _ => None,
        })
        .max()
        .unwrap_or_default()
}

pub(crate) fn sunlight_disadvantage(state: &GameState, catalog: &RulesetCatalog) -> bool {
    let Some(character) = &state.character else {
        return false;
    };
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .any(|effect| matches!(effect, crate::AtomicEffect::DisadvantageInDirectSunlight))
}

pub(crate) fn sight_in_direct_sunlight(check: &crate::AbilityCheckDefinition) -> bool {
    check.tags.iter().any(|tag| {
        matches!(
            tag,
            crate::AbilityCheckTag::SightInLight {
                light: AmbientLight::DirectSunlight,
                ..
            } | crate::AbilityCheckTag::ObserverInDirectSunlight
        )
    })
}

pub(crate) fn check_vision(
    state: &GameState,
    catalog: &RulesetCatalog,
    check: &crate::AbilityCheckDefinition,
) -> Result<Option<VisionMode>, String> {
    let mut sight = check.tags.iter().filter_map(|tag| match tag {
        crate::AbilityCheckTag::SightInLight {
            light,
            distance_feet,
        } => Some(VisionMode::at(
            *light,
            *distance_feet,
            darkvision_range(state, catalog),
        )),
        _ => None,
    });
    let vision = sight.next();
    let observer_sunlight = check
        .tags
        .iter()
        .filter(|tag| matches!(tag, crate::AbilityCheckTag::ObserverInDirectSunlight))
        .count();
    if (observer_sunlight > 0 && (vision.is_none() || observer_sunlight != 1))
        || vision.is_some()
            && (check.ability != crate::Ability::Wisdom
                || check.skill.is_none()
                || sight.next().is_some())
    {
        return Err("a sight check requires one light condition and a Wisdom skill".into());
    }
    if vision == Some(VisionMode::Unseen) {
        return Err("the subject cannot be seen in this light".into());
    }
    Ok(vision)
}

pub(crate) fn observe(
    state: &GameState,
    catalog: &RulesetCatalog,
    light: AmbientLight,
    distance_feet: u16,
    subject: &VisualSubject,
) -> Result<VisualObservation, String> {
    if !subject.is_valid() || !can_observe(state) {
        return Err("the authored visual subject is invalid".into());
    }
    let vision = VisionMode::at(light, distance_feet, darkvision_range(state, catalog));
    Ok(VisualObservation {
        scene: state.active_scene.clone(),
        light,
        distance_feet,
        vision,
        subject: (vision != VisionMode::Unseen).then(|| SeenSubject {
            id: subject.id.clone(),
            name: subject.name.clone(),
            description: if vision == VisionMode::Darkvision {
                subject.grayscale_description.clone()
            } else {
                subject.description.clone()
            },
        }),
    })
}

fn can_observe(state: &GameState) -> bool {
    state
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

pub(crate) fn valid_observation(
    state: &GameState,
    catalog: &RulesetCatalog,
    observation: &VisualObservation,
) -> bool {
    let vision = VisionMode::at(
        observation.light,
        observation.distance_feet,
        darkvision_range(state, catalog),
    );
    can_observe(state)
        && observation.scene == state.active_scene
        && observation.vision == vision
        && match &observation.subject {
            Some(subject) => {
                vision != VisionMode::Unseen
                    && !subject.name.trim().is_empty()
                    && !subject.description.trim().is_empty()
            }
            None => vision == VisionMode::Unseen,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Ability, AbilityScores, AtomicEffect, CastingStyle, CharacterAggregate, FeatureDefinition,
        GameEvent, InventoryRules, LootRules, MagicRules, PlayerCharacter, SpellPreparation,
        SpellSlotState, SpellcastingState, WorldState, apply_events_with_magic_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameState, RulesetCatalog, VisualSubject) {
        let feature = id("test.feature.darkvision");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Darkvision".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::Darkvision { range_feet: 120 }],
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
        let subject = VisualSubject {
            id: id("test.subject.star"),
            name: "Star".into(),
            description: "A blue star.".into(),
            grayscale_description: "A pale star.".into(),
        };
        (state, catalog, subject)
    }

    #[test]
    fn light_and_range_resolve_to_the_expected_vision() {
        assert_eq!(
            VisionMode::at(AmbientLight::Bright, 200, 0),
            VisionMode::Bright
        );
        assert_eq!(
            VisionMode::at(AmbientLight::Dim, 120, 120),
            VisionMode::Bright
        );
        assert_eq!(VisionMode::at(AmbientLight::Dim, 121, 120), VisionMode::Dim);
        assert_eq!(
            VisionMode::at(AmbientLight::Darkness, 120, 120),
            VisionMode::Darkvision
        );
        assert_eq!(
            VisionMode::at(AmbientLight::Darkness, 121, 120),
            VisionMode::Unseen
        );
        assert_eq!(
            VisionMode::at(AmbientLight::Darkness, 0, 0),
            VisionMode::Unseen
        );
        assert!(VisionMode::Darkvision.impairs_sight_perception());
        assert!(!VisionMode::Bright.impairs_sight_perception());
    }

    #[test]
    fn direct_sunlight_is_distinct_from_other_bright_light() {
        let (mut state, mut catalog, _) = fixture();
        let feature = id("test.feature.sunlight");
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Sunlight".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::DisadvantageInDirectSunlight],
        });
        let mut check = crate::AbilityCheckDefinition {
            ability: Ability::Wisdom,
            skill: Some(id("test.skill.perception")),
            tags: vec![crate::AbilityCheckTag::SightInLight {
                light: AmbientLight::Bright,
                distance_feet: 20,
            }],
            dc: 12,
            stealth: None,
            mode: crate::RollMode::Normal,
            modifier: 0,
            success_target: None,
            failure_target: None,
        };
        assert_eq!(
            VisionMode::at(AmbientLight::DirectSunlight, 20, 0),
            VisionMode::Bright
        );
        assert!(!sight_in_direct_sunlight(&check));
        assert!(!sunlight_disadvantage(&state, &catalog));
        state.character.as_mut().unwrap().features.insert(feature);
        assert!(sunlight_disadvantage(&state, &catalog));
        check
            .tags
            .push(crate::AbilityCheckTag::ObserverInDirectSunlight);
        assert!(sight_in_direct_sunlight(&check));
        assert_eq!(
            check_vision(&state, &catalog, &check),
            Ok(Some(VisionMode::Bright))
        );
        check.tags.remove(0);
        assert!(check_vision(&state, &catalog, &check).is_err());
    }

    #[test]
    fn observations_reveal_only_visible_details_and_validate_replay() {
        let (mut state, catalog, subject) = fixture();
        assert_eq!(darkvision_range(&state, &catalog), 120);
        let seen = observe(&state, &catalog, AmbientLight::Darkness, 120, &subject).unwrap();
        assert_eq!(seen.subject.as_ref().unwrap().description, "A pale star.");
        let distant = observe(&state, &catalog, AmbientLight::Darkness, 121, &subject).unwrap();
        assert!(distant.subject.is_none());
        state.character.as_mut().unwrap().features.clear();
        let ordinary = observe(&state, &catalog, AmbientLight::Darkness, 80, &subject).unwrap();
        assert!(ordinary.subject.is_none());
        let magic = MagicRules::new(0, SpellPreparation::KnownSpells).unwrap();
        let choice = GameEvent::SceneChoiceResolved {
            choice_id: "look".into(),
        };
        apply_events_with_magic_rules(
            &mut state,
            &[
                choice.clone(),
                GameEvent::VisualObservationResolved {
                    observation: Box::new(seen),
                },
            ],
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &magic,
        );
        assert!(state.visual_observation.is_none());
        apply_events_with_magic_rules(
            &mut state,
            &[
                choice,
                GameEvent::VisualObservationResolved {
                    observation: Box::new(ordinary.clone()),
                },
            ],
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &magic,
        );
        assert_eq!(state.visual_observation, Some(ordinary));
        let saved: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(saved.visual_observation, state.visual_observation);
    }
}
