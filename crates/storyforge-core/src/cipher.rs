use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{AtomicEffect, ContentId, GameState, RulesetCatalog, derive_character_in_world};

/// A written cipher created in play. Its plaintext is retained in the save
/// so the author can read it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrittenCipher {
    /// Stable identifier within this run.
    pub id: u64,
    /// Player-facing title.
    pub title: String,
    /// Encoded message shown when the cipher is written.
    pub ciphertext: String,
    /// Intelligence score plus proficiency bonus when the cipher was created.
    pub difficulty: i16,
    plaintext: String,
}

impl WrittenCipher {
    /// Returns the author's original message.
    #[must_use]
    pub fn plaintext(&self) -> &str {
        &self.plaintext
    }
}

/// Returns the ability and proficiency values used by an active writing feature.
fn writing_profile<'a>(
    state: &GameState,
    catalog: &'a RulesetCatalog,
) -> Option<(&'a ContentId, &'a ContentId)> {
    let character = state.character.as_ref()?;
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .find_map(|effect| match effect {
            AtomicEffect::GrantWrittenCiphers {
                ability,
                proficiency,
            } => Some((ability, proficiency)),
            _ => None,
        })
}

/// Whether the current character has a feature that permits writing ciphers.
#[must_use]
pub fn can_write_ciphers(state: &GameState, catalog: &RulesetCatalog) -> bool {
    writing_profile(state, catalog).is_some()
}

/// Plans an authored cipher without changing state or consuming randomness.
pub(crate) fn plan_write_cipher(
    state: &GameState,
    catalog: &RulesetCatalog,
    title: &str,
    plaintext: &str,
) -> Result<WrittenCipher, String> {
    let (ability, proficiency) =
        writing_profile(state, catalog).ok_or("the character cannot create written ciphers")?;
    let title = title.trim();
    let plaintext = plaintext.trim();
    if title.is_empty() || title.chars().count() > 64 || title.chars().any(char::is_control) {
        return Err("a cipher title must contain 1 to 64 printable characters".into());
    }
    if plaintext.is_empty()
        || plaintext.chars().count() > 1_000
        || plaintext.chars().any(char::is_control)
    {
        return Err("a cipher message must contain 1 to 1,000 printable characters".into());
    }
    let character = state.character.as_ref().ok_or("a character is required")?;
    let derived = derive_character_in_world(
        character,
        catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
    )
    .map_err(|error| error.to_string())?;
    let score = derived
        .ability_scores
        .get(ability)
        .ok_or("the cipher ability is unavailable")?;
    let bonus = derived
        .values
        .get(proficiency)
        .ok_or("the cipher proficiency bonus is unavailable")?;
    let bonus =
        i16::try_from(*bonus).map_err(|_| "the cipher proficiency bonus is out of range")?;
    let difficulty = score
        .checked_add(bonus)
        .filter(|value| *value > 0)
        .ok_or("the cipher difficulty is out of range")?;
    let id = state.ciphers.last_key_value().map_or(Ok(1), |(id, _)| {
        id.checked_add(1)
            .ok_or("the cipher identifier is out of range")
    })?;
    Ok(WrittenCipher {
        id,
        title: title.to_owned(),
        ciphertext: encode_message(plaintext, id),
        difficulty,
        plaintext: plaintext.to_owned(),
    })
}

/// Uses a deterministic substitution alphabet for the game's written script.
fn encode_message(message: &str, id: u64) -> String {
    let mut alphabet: BTreeSet<char> = ('a'..='z').collect();
    alphabet.extend(
        message
            .chars()
            .filter(|ch| ch.is_alphabetic())
            .filter_map(|ch| ch.to_lowercase().next()),
    );
    let alphabet: Vec<char> = alphabet.into_iter().collect();
    let shift = usize::try_from((id - 1) % u64::try_from(alphabet.len() - 1).unwrap()).unwrap() + 1;
    let mut encoded = String::new();
    for ch in message.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let Some(index) = alphabet.iter().position(|letter| *letter == lower) else {
            encoded.push(ch);
            continue;
        };
        let replacement = alphabet[(index + shift) % alphabet.len()];
        if ch.is_uppercase() {
            encoded.extend(replacement.to_uppercase());
        } else {
            encoded.push(replacement);
        }
    }
    encoded
}

/// Accepts a written event only when its contents match the current rules and state.
pub(crate) fn apply_written_cipher(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    cipher: &WrittenCipher,
) {
    if plan_write_cipher(state, catalog, &cipher.title, &cipher.plaintext).as_ref() == Ok(cipher) {
        state.ciphers.insert(cipher.id, cipher.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AbilityDefinition, CharacterAggregate, DerivedDefinition, FeatureDefinition, RuleFormula,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameState, RulesetCatalog) {
        let ability = id("test.ability.intelligence");
        let bonus = id("test.derived.proficiency");
        let feature = id("test.feature.ciphers");
        let mut catalog = RulesetCatalog::default();
        catalog.abilities.push(AbilityDefinition {
            id: ability.clone(),
            title: "Intelligence".into(),
            abbreviation: "INT".into(),
            minimum: 1,
            maximum: 20,
        });
        catalog.derived.push(DerivedDefinition {
            id: bonus.clone(),
            title: "Proficiency".into(),
            formula: RuleFormula::ProficiencyBonus,
        });
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Ciphers".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::GrantWrittenCiphers {
                ability: ability.clone(),
                proficiency: bonus,
            }],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.abilities.insert(ability, 16);
        character.features.insert(feature);
        let mut state = GameState::new(id("test.scene.start"));
        state.character = Some(character);
        (state, catalog)
    }

    #[test]
    fn writing_uses_current_scores_and_replays_without_mutation_on_forgery() {
        let (mut state, catalog) = fixture();
        let cipher = plan_write_cipher(&state, &catalog, " Letter ", " Meet at dusk ").unwrap();
        assert_eq!(cipher.id, 1);
        assert_eq!(cipher.title, "Letter");
        assert_eq!(cipher.plaintext(), "Meet at dusk");
        assert_ne!(cipher.ciphertext, cipher.plaintext());
        assert_eq!(cipher.difficulty, 18);
        let mut forged = cipher.clone();
        forged.difficulty += 1;
        apply_written_cipher(&mut state, &catalog, &forged);
        assert!(state.ciphers.is_empty());
        apply_written_cipher(&mut state, &catalog, &cipher);
        assert_eq!(state.ciphers.get(&1), Some(&cipher));
        apply_written_cipher(&mut state, &catalog, &cipher);
        assert_eq!(state.ciphers.len(), 1);
        assert_eq!(
            plan_write_cipher(&state, &catalog, "Next", "Another message")
                .unwrap()
                .id,
            2
        );
        let saved = ron::to_string(&state).unwrap();
        let restored: GameState = ron::from_str(&saved).unwrap();
        assert_eq!(restored.ciphers, state.ciphers);
    }

    #[test]
    fn writing_requires_the_feature_and_valid_text() {
        let (mut state, catalog) = fixture();
        assert!(plan_write_cipher(&state, &catalog, "", "message").is_err());
        assert!(plan_write_cipher(&state, &catalog, "Title", "  ").is_err());
        assert!(plan_write_cipher(&state, &catalog, "Title", "line\nbreak").is_err());
        assert!(plan_write_cipher(&state, &catalog, "Title", &"a".repeat(1_001)).is_err());
        state.character.as_mut().unwrap().features.clear();
        assert!(!can_write_ciphers(&state, &catalog));
        assert!(plan_write_cipher(&state, &catalog, "Title", "message").is_err());
        assert!(state.ciphers.is_empty());
    }

    #[test]
    fn substitution_handles_unicode_and_keeps_punctuation() {
        let encoded = encode_message("Élan, café! 42", 3);
        assert_ne!(encoded, "Élan, café! 42");
        assert!(encoded.contains(", "));
        assert!(encoded.ends_with("! 42"));
        assert_eq!(encoded, encode_message("Élan, café! 42", 3));
    }
}
