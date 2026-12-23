use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{AtomicEffect, ContentId, GameState, RulesetCatalog, derive_character_in_state};

/// An authored cipher that can be discovered during play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CipherDefinition {
    /// Stable content identifier.
    pub id: ContentId,
    /// Player-facing title.
    pub title: String,
    /// Name of the person who wrote the cipher.
    pub author: String,
    /// Original message, revealed after deciphering.
    pub plaintext: String,
    /// Ability used by readers to decipher this text.
    pub ability: ContentId,
    /// Author's ability score when the cipher was written.
    pub author_intelligence: i16,
    /// Author's proficiency bonus when the cipher was written.
    pub author_proficiency: i16,
    /// Optional spell that reveals this particular magically concealed message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_spell: Option<ContentId>,
}

impl CipherDefinition {
    /// Whether the authored text and difficulty are usable.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        valid_text(&self.title, 64)
            && valid_text(&self.author, 64)
            && valid_text(&self.plaintext, 1_000)
            && self.author_intelligence > 0
            && self.author_proficiency >= 0
            && self
                .author_intelligence
                .checked_add(self.author_proficiency)
                .is_some()
    }

    /// Whether the definition also references an ability in the ruleset.
    #[must_use]
    pub fn is_valid_for(&self, catalog: &RulesetCatalog) -> bool {
        self.is_valid()
            && catalog
                .abilities
                .iter()
                .any(|ability| ability.id == self.ability)
            && self.reveal_spell.as_ref().is_none_or(|id| {
                catalog.spells.iter().any(|spell| {
                    spell.id == *id
                        && spell.effects.is_empty()
                        && spell.cantrip_scaling.is_empty()
                        && spell.upcast.is_empty()
                        && !spell.ritual
                        && spell.casting == crate::SpellCasting::default()
                })
            })
    }

    /// The difficulty recorded by the author's ability score and proficiency.
    #[must_use]
    pub fn difficulty(&self) -> Option<i16> {
        self.author_intelligence
            .checked_add(self.author_proficiency)
            .filter(|value| *value > 0)
    }

    /// Returns the encoded message in the author's script.
    #[must_use]
    pub fn ciphertext(&self) -> String {
        let seed = self
            .id
            .as_str()
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            });
        encode_message(&self.plaintext, seed.max(1))
    }
}

/// How a character gained access to an authored cipher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CipherAccess {
    /// The author taught the code.
    Taught,
    /// An authored magical effect deciphered the text.
    Magic,
    /// The character succeeded on an Intelligence check.
    IntelligenceCheck,
}

/// A discovered cipher and the reader's access to its original message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredCipher {
    definition: CipherDefinition,
    access: Option<CipherAccess>,
}

impl DiscoveredCipher {
    pub(crate) fn new(definition: CipherDefinition) -> Self {
        Self {
            definition,
            access: None,
        }
    }

    /// The stable identifier of the discovered cipher.
    #[must_use]
    pub fn id(&self) -> &ContentId {
        &self.definition.id
    }

    /// The title visible on the cipher.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.definition.title
    }

    /// The visible author's name.
    #[must_use]
    pub fn author(&self) -> &str {
        &self.definition.author
    }

    /// The encoded text, visible before deciphering.
    #[must_use]
    pub fn ciphertext(&self) -> String {
        self.definition.ciphertext()
    }

    /// The original text when the character has gained access.
    #[must_use]
    pub fn readable_text(&self) -> Option<&str> {
        self.access.map(|_| self.definition.plaintext.as_str())
    }

    /// The method used to decipher this text, if any.
    #[must_use]
    pub const fn access(&self) -> Option<CipherAccess> {
        self.access
    }

    /// The spell that can reveal this inscription, when the author provided one.
    #[must_use]
    pub fn reveal_spell(&self) -> Option<&ContentId> {
        self.definition.reveal_spell.as_ref()
    }

    pub(crate) fn is_valid_for(&self, catalog: &RulesetCatalog) -> bool {
        self.definition.is_valid_for(catalog)
    }

    pub(crate) fn grant(&mut self, method: CipherAccess) {
        self.access.get_or_insert(method);
    }

    pub(crate) fn matches(&self, definition: &CipherDefinition) -> bool {
        &self.definition == definition
    }
}

fn valid_text(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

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
    /// Characters taught this code by its author.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    taught_to: BTreeSet<ContentId>,
}

impl WrittenCipher {
    /// Returns the author's original message.
    #[must_use]
    pub fn plaintext(&self) -> &str {
        &self.plaintext
    }

    /// Returns the characters who have learned this cipher from its author.
    #[must_use]
    pub fn recipients(&self) -> &BTreeSet<ContentId> {
        &self.taught_to
    }

    pub(crate) fn teach(&mut self, actor: ContentId) {
        self.taught_to.insert(actor);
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
    let derived =
        derive_character_in_state(character, catalog, state).map_err(|error| error.to_string())?;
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
        taught_to: BTreeSet::new(),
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

/// Builds the Intelligence check used to decipher a discovered inscription.
pub(crate) fn decipher_request(
    state: &GameState,
    catalog: &RulesetCatalog,
    cipher: &ContentId,
) -> Result<(crate::DiceRollRequest, i16), String> {
    let found = state
        .discovered_ciphers
        .get(cipher)
        .ok_or("the cipher has not been discovered")?;
    if found.access.is_some() {
        return Err("the cipher is already deciphered".into());
    }
    if !found.definition.is_valid_for(catalog) {
        return Err("the cipher definition is invalid".into());
    }
    let character = state.character.as_ref().ok_or("a character is required")?;
    let derived =
        derive_character_in_state(character, catalog, state).map_err(|error| error.to_string())?;
    let modifier = derived
        .ability_modifiers
        .get(&found.definition.ability)
        .ok_or("the cipher ability is unavailable")?;
    let modifier = i16::try_from(*modifier).map_err(|_| "the cipher modifier is out of range")?;
    let difficulty = found
        .definition
        .difficulty()
        .ok_or("the cipher difficulty is out of range")?;
    let mode = crate::engine::saving_throw_ability(&found.definition.ability).map_or(
        crate::RollMode::Normal,
        |ability| {
            crate::engine::condition_check_mode(
                state,
                catalog,
                ability,
                crate::RollMode::Normal,
                false,
            )
        },
    );
    Ok((
        crate::DiceRollRequest {
            label: format!("Decipher {}", found.title()),
            dice: vec![crate::DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
        difficulty,
    ))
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

    fn authored_cipher() -> CipherDefinition {
        CipherDefinition {
            id: id("test.cipher.note"),
            title: "Note".into(),
            author: "Iren".into(),
            plaintext: "Meet at dusk".into(),
            ability: id("test.ability.intelligence"),
            author_intelligence: 1,
            author_proficiency: 0,
            reveal_spell: None,
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test checks both outcomes and replay integrity"
    )]
    fn foresight_deciphering_preserves_randomness_and_rejects_forged_replay() {
        use crate::{AtomicEffect, ClassLevel, GameCommand, GameEngine, GameEvent};

        let (mut state, mut catalog) = fixture();
        let class = id("test.class.diviner");
        let feature = id("test.feature.foresight");
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Foresight".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::GrantForesight {
                classes: vec![class.clone()],
                rolls: 2,
                improved_at_level: 10,
                improved_rolls: 3,
            }],
        });
        let character = state.character.as_mut().unwrap();
        character.classes.push(ClassLevel {
            class_id: class,
            level: 1,
            hit_die: 6,
        });
        character.features.insert(feature);
        state.foresight_rolls = vec![20, 1];
        let mut definition = authored_cipher();
        definition.author_intelligence = 14;
        definition.author_proficiency = 2;
        let cipher = definition.id.clone();
        state
            .discovered_ciphers
            .insert(cipher.clone(), DiscoveredCipher::new(definition));
        let replay = |target: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_magic_rules(
                target,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &catalog,
                &crate::MagicRules::default(),
            );
        };
        for (index, value, success) in [(0, 20, true), (1, 1, false)] {
            let mut engine = GameEngine::new_with_ruleset(
                state.clone(),
                42,
                crate::InventoryRules::default(),
                catalog.clone(),
            );
            assert!(engine.can_use_cipher_foresight(&cipher));
            let rejected = engine.dispatch(GameCommand::DecipherCipherWithForesight {
                cipher: cipher.clone(),
                roll_index: 9,
            });
            assert!(matches!(
                rejected.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().foresight_rolls, state.foresight_rolls);
            let events = engine.dispatch(GameCommand::DecipherCipherWithForesight {
                cipher: cipher.clone(),
                roll_index: index,
            });
            let [
                GameEvent::CipherDeciphered {
                    roll,
                    success: actual,
                    ..
                },
            ] = events.as_slice()
            else {
                panic!("expected a cipher check")
            };
            assert_eq!(roll.dice[0].value, value);
            assert_eq!(*actual, success);
            assert_eq!(engine.state().rng_counter, state.rng_counter);
            assert_eq!(engine.state().foresight_rolls.len(), 1);
            let mut restored = state.clone();
            replay(&mut restored, &events);
            assert_eq!(
                restored.discovered_ciphers,
                engine.state().discovered_ciphers
            );
            assert_eq!(restored.foresight_rolls, engine.state().foresight_rolls);
            assert_eq!(restored.rng_counter, state.rng_counter);
            let mut forged = events;
            let GameEvent::CipherDeciphered { roll, .. } = &mut forged[0] else {
                unreachable!()
            };
            roll.dice[0].value = 10;
            roll.total = 13;
            let mut unchanged = state.clone();
            replay(&mut unchanged, &forged);
            assert_eq!(unchanged, state);
        }
        state.character.as_mut().unwrap().features.clear();
        let mut engine = GameEngine::new_with_ruleset(
            state.clone(),
            42,
            crate::InventoryRules::default(),
            catalog,
        );
        assert!(!engine.can_use_cipher_foresight(&cipher));
        assert!(matches!(
            engine
                .dispatch(GameCommand::DecipherCipherWithForesight {
                    cipher,
                    roll_index: 0,
                })
                .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().foresight_rolls, state.foresight_rolls);
    }

    #[test]
    fn deciphering_uses_the_readers_ability_and_preserves_failed_checks() {
        let (mut state, catalog) = fixture();
        let definition = authored_cipher();
        assert!(definition.is_valid_for(&catalog));
        assert_ne!(definition.ciphertext(), definition.plaintext);
        state.discovered_ciphers.insert(
            definition.id.clone(),
            DiscoveredCipher::new(definition.clone()),
        );
        let (request, dc) = decipher_request(&state, &catalog, &definition.id).unwrap();
        assert_eq!(request.modifier, 3);
        assert_eq!(dc, 1);
        let mut engine = crate::GameEngine::new_with_ruleset(
            state.clone(),
            7,
            crate::InventoryRules::default(),
            catalog.clone(),
        );
        let before_check = engine.state().clone();
        let events = engine.dispatch(crate::GameCommand::DecipherCipher {
            cipher: definition.id.clone(),
        });
        assert!(matches!(
            events.first(),
            Some(crate::GameEvent::CipherDeciphered { success: true, .. })
        ));
        assert_eq!(engine.state().rng_counter, state.rng_counter + 1);
        let mut replayed = before_check.clone();
        crate::apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &catalog,
            &crate::MagicRules::default(),
        );
        assert_eq!(
            replayed.discovered_ciphers,
            engine.state().discovered_ciphers
        );
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let mut forged = events.clone();
        let crate::GameEvent::CipherDeciphered { roll, .. } = &mut forged[0] else {
            unreachable!()
        };
        roll.total += 1;
        let mut unchanged = before_check.clone();
        crate::apply_events_with_magic_rules(
            &mut unchanged,
            &forged,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &catalog,
            &crate::MagicRules::default(),
        );
        assert_eq!(unchanged, before_check);
        assert_eq!(
            engine.state().discovered_ciphers[&definition.id].readable_text(),
            Some("Meet at dusk")
        );
        let mut before = engine.state().clone();
        let rejected = engine.dispatch(crate::GameCommand::DecipherCipher {
            cipher: definition.id.clone(),
        });
        assert!(matches!(
            rejected.first(),
            Some(crate::GameEvent::CommandRejected { .. })
        ));
        before.event_log.extend(rejected);
        assert_eq!(engine.state(), &before);

        let mut difficult = definition;
        difficult.author_intelligence = 20;
        difficult.author_proficiency = 6;
        state.discovered_ciphers.insert(
            difficult.id.clone(),
            DiscoveredCipher::new(difficult.clone()),
        );
        let mut engine = crate::GameEngine::new_with_ruleset(
            state.clone(),
            7,
            crate::InventoryRules::default(),
            catalog,
        );
        let events = engine.dispatch(crate::GameCommand::DecipherCipher {
            cipher: difficult.id.clone(),
        });
        assert!(matches!(
            events.first(),
            Some(crate::GameEvent::CipherDeciphered { success: false, .. })
        ));
        assert_eq!(engine.state().rng_counter, state.rng_counter + 1);
        assert_eq!(
            engine.state().discovered_ciphers[&difficult.id].readable_text(),
            None
        );
        let saved = ron::to_string(engine.state()).unwrap();
        let restored: GameState = ron::from_str(&saved).unwrap();
        assert_eq!(
            restored.discovered_ciphers,
            engine.state().discovered_ciphers
        );
    }

    #[test]
    fn authored_cipher_requires_a_known_ability_and_printable_text() {
        let (_, catalog) = fixture();
        let mut definition = authored_cipher();
        definition.ability = id("test.ability.missing");
        assert!(!definition.is_valid_for(&catalog));
        definition.ability = id("test.ability.intelligence");
        definition.plaintext = "one\ntwo".into();
        assert!(!definition.is_valid_for(&catalog));
        definition.plaintext = "valid".into();
        definition.author_intelligence = i16::MAX;
        definition.author_proficiency = 1;
        assert!(!definition.is_valid_for(&catalog));
    }
}
