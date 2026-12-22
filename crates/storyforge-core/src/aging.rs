use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    AtomicEffect, CharacterAggregate, ContentId, DiceGroup, DiceRoll, DiceRollRequest, GameEvent,
    GameState, RollMode, RulesetCatalog,
};

/// A temporary increase to the character's apparent and effective age.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryAge {
    /// Years added by the effect.
    pub years: u16,
    /// Minutes until the increase expires.
    pub remaining_minutes: u32,
}

/// Persistent age information. An unknown starting age remains unknown in older saves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgingState {
    /// Age at character creation, when supplied.
    pub initial_years: Option<u16>,
    /// Whole minutes accumulated toward natural aging.
    pub elapsed_minutes: u64,
    /// Tenths of an aging minute retained when the natural aging rate is reduced.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elapsed_tenths: u8,
    /// Temporary increases keyed by their source. Reapplying a source replaces it.
    pub temporary: BTreeMap<ContentId, TemporaryAge>,
}

// Serde supplies a reference to skip_serializing_if predicates.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// Rate at which natural age advances with the campaign clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NaturalAgeRate {
    Frozen,
    Normal,
    OneTenth,
}

impl AgingState {
    /// Whether this state can be omitted from a save.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.initial_years.is_none()
            && self.elapsed_minutes == 0
            && self.elapsed_tenths == 0
            && self.temporary.is_empty()
    }

    /// Total temporary years currently applied.
    #[must_use]
    pub fn temporary_years(&self) -> u64 {
        self.temporary
            .values()
            .map(|effect| u64::from(effect.years))
            .sum()
    }

    /// Current age, when the starting age is known.
    #[must_use]
    pub fn current_years(&self, year_days: Option<u16>) -> Option<u64> {
        let year_minutes = year_days
            .filter(|days| *days > 0)
            .map(|days| u64::from(days) * 1440);
        self.initial_years.map(|years| {
            u64::from(years)
                .saturating_add(year_minutes.map_or(0, |length| self.elapsed_minutes / length))
                .saturating_add(self.temporary_years())
        })
    }

    pub(crate) fn advance(&mut self, minutes: u32, year_days: Option<u16>, rate: NaturalAgeRate) {
        if self.initial_years.is_some() && year_days.is_some_and(|days| days > 0) {
            match rate {
                NaturalAgeRate::Frozen => {}
                NaturalAgeRate::Normal => {
                    self.elapsed_minutes = self.elapsed_minutes.saturating_add(u64::from(minutes));
                }
                NaturalAgeRate::OneTenth => {
                    let tenths = u64::from(self.elapsed_tenths) + u64::from(minutes);
                    self.elapsed_minutes = self.elapsed_minutes.saturating_add(tenths / 10);
                    self.elapsed_tenths = u8::try_from(tenths % 10).unwrap_or(0);
                }
            }
        }
        self.temporary.retain(|_, effect| {
            effect.remaining_minutes = effect.remaining_minutes.saturating_sub(minutes);
            effect.remaining_minutes > 0
        });
    }
}

/// An authored magical aging effect, such as a potion dose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicalAging {
    /// Item responsible for the effect.
    pub source: ContentId,
    /// Dice whose total determines the years added.
    pub dice: Vec<DiceGroup>,
    /// Duration of the increase in minutes.
    pub minutes: u32,
}

impl MagicalAging {
    /// Whether the effect has a known source and a safe, nonempty dice expression.
    #[must_use]
    pub fn is_valid_for(&self, catalog: &RulesetCatalog) -> bool {
        self.minutes > 0
            && catalog.items.iter().any(|item| item.id == self.source)
            && !self.dice.is_empty()
            && self
                .dice
                .iter()
                .all(|group| group.count > 0 && group.sides >= 2)
            && i16::try_from(
                self.dice
                    .iter()
                    .map(|group| u64::from(group.count) * u64::from(group.sides))
                    .sum::<u64>(),
            )
            .is_ok()
    }

    pub(crate) fn request(&self) -> DiceRollRequest {
        DiceRollRequest {
            label: "Magical aging".into(),
            dice: self.dice.clone(),
            modifier: 0,
            mode: RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        }
    }
}

pub(crate) fn is_frozen(character: &CharacterAggregate, catalog: &RulesetCatalog) -> bool {
    catalog.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature
                .effects
                .iter()
                .any(|effect| matches!(effect, AtomicEffect::FreezeAge))
    })
}

pub(crate) fn natural_age_rate(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> NaturalAgeRate {
    if is_frozen(character, catalog) {
        return NaturalAgeRate::Frozen;
    }
    if catalog.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature.effects.contains(&AtomicEffect::AgeAtOneTenthRate)
    }) {
        NaturalAgeRate::OneTenth
    } else {
        NaturalAgeRate::Normal
    }
}

pub(crate) fn valid_event(
    state: &GameState,
    catalog: &RulesetCatalog,
    events: &[GameEvent],
    index: usize,
) -> bool {
    let Some(GameEvent::MagicalAgingResolved { effect, roll }) = events.get(index) else {
        return false;
    };
    let Some(character) = state.character.as_ref() else {
        return false;
    };
    index > 0
        && matches!(
            events.get(index - 1),
            Some(GameEvent::SceneChoiceResolved { .. })
        )
        && state.world.is_some()
        && effect.is_valid_for(catalog)
        && if is_frozen(character, catalog) {
            roll.is_none()
        } else {
            let mut rng = crate::engine::rng_from_state(state);
            crate::roll_dice(&mut rng, &effect.request()).as_ref() == roll.as_deref()
        }
}

pub(crate) fn apply(state: &mut GameState, effect: &MagicalAging, roll: Option<&DiceRoll>) {
    if let (Some(character), Some(roll)) = (state.character.as_mut(), roll)
        && let Ok(years) = u16::try_from(roll.total)
    {
        character.age.temporary.insert(
            effect.source.clone(),
            TemporaryAge {
                years,
                remaining_minutes: effect.minutes,
            },
        );
        state.rng_counter = state
            .rng_counter
            .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_age_and_temporary_effects_follow_elapsed_time() {
        let source = ContentId::new("test.item.potion").unwrap();
        let mut age = AgingState {
            initial_years: Some(20),
            ..AgingState::default()
        };
        age.temporary.insert(
            source,
            TemporaryAge {
                years: 7,
                remaining_minutes: 60,
            },
        );
        assert_eq!(age.current_years(Some(1)), Some(27));
        age.advance(59, Some(1), NaturalAgeRate::Normal);
        assert_eq!(age.current_years(Some(1)), Some(27));
        age.advance(1, Some(1), NaturalAgeRate::Frozen);
        assert!(age.temporary.is_empty());
        assert_eq!(age.elapsed_minutes, 59);
        age.advance(1381, Some(1), NaturalAgeRate::Normal);
        assert_eq!(age.current_years(Some(1)), Some(21));
        assert_eq!(age.current_years(None), Some(20));
    }

    #[test]
    fn reduced_age_keeps_fractional_minutes_across_saves_and_rate_changes() {
        let mut age = AgingState {
            initial_years: Some(20),
            ..AgingState::default()
        };
        for _ in 0..9 {
            age.advance(1, Some(1), NaturalAgeRate::OneTenth);
        }
        assert_eq!(age.elapsed_minutes, 0);
        assert_eq!(age.elapsed_tenths, 9);
        let mut restored: AgingState = ron::from_str(&ron::to_string(&age).unwrap()).unwrap();
        restored.advance(1, Some(1), NaturalAgeRate::Frozen);
        restored.advance(1, Some(1), NaturalAgeRate::Normal);
        restored.advance(1, Some(1), NaturalAgeRate::OneTenth);
        assert_eq!(restored.elapsed_minutes, 2);
        assert_eq!(restored.elapsed_tenths, 0);
        restored.advance(14_380, Some(1), NaturalAgeRate::OneTenth);
        assert_eq!(restored.current_years(Some(1)), Some(21));
        let old: AgingState =
            ron::from_str("(initial_years:Some(20),elapsed_minutes:7,temporary:{})").unwrap();
        assert_eq!(old.elapsed_tenths, 0);
        assert_eq!(old.elapsed_minutes, 7);
    }

    #[test]
    fn frozen_age_takes_precedence_over_reduced_age() {
        let slow = ContentId::new("test.feature.slow").unwrap();
        let frozen = ContentId::new("test.feature.frozen").unwrap();
        let mut character =
            CharacterAggregate::new(ContentId::new("test.rules").unwrap(), "1".into());
        let mut catalog = RulesetCatalog::default();
        for (id, effect) in [
            (slow.clone(), AtomicEffect::AgeAtOneTenthRate),
            (frozen.clone(), AtomicEffect::FreezeAge),
        ] {
            catalog.features.push(crate::FeatureDefinition {
                id,
                title: String::new(),
                description: String::new(),
                prerequisites: vec![],
                effects: vec![effect],
            });
        }
        assert_eq!(
            natural_age_rate(&character, &catalog),
            NaturalAgeRate::Normal
        );
        character.features.insert(slow);
        assert_eq!(
            natural_age_rate(&character, &catalog),
            NaturalAgeRate::OneTenth
        );
        character.features.insert(frozen);
        assert_eq!(
            natural_age_rate(&character, &catalog),
            NaturalAgeRate::Frozen
        );
    }

    #[test]
    fn unknown_starting_age_stays_unknown() {
        let mut age = AgingState::default();
        age.advance(1440, Some(1), NaturalAgeRate::Normal);
        assert!(age.is_empty());
        assert_eq!(age.current_years(Some(1)), None);
    }
}
