//! Converts legacy character snapshots into the ruleset-neutral aggregate.
//!
//! This adapter keeps source fields lossless under `legacy.*` IDs and only
//! activates pack-defined effects when an explicit catalog is available.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    CharacterAggregate, CharacterIdentity, CharacterOrigin, CharacterResource,
    CharacterSpellcasting, ClassLevel, apply_option, content_id,
};
use crate::{CharacterError, ContentId, PlayerCharacter, ProficiencyDomain, RulesetCatalog};

impl CharacterAggregate {
    /// Converts a pre-ruleset character without discarding any existing choice.
    ///
    /// Legacy values are placed under stable `legacy.*` categories and source
    /// keys so the later ruleset-specific migration can refine them explicitly.
    /// No old field is inferred into a new mechanical feature here.
    ///
    /// # Errors
    ///
    /// Returns [`CharacterError::InvalidContentId`] only if an internal
    /// migration identifier fails the content ID contract.
    #[expect(
        clippy::too_many_lines,
        reason = "legacy migration keeps every source field explicit and auditable"
    )]
    pub fn from_legacy(
        character: &PlayerCharacter,
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
    ) -> Result<Self, CharacterError> {
        if matches!(character.casting_style, crate::CastingStyle::Configured(_)) {
            return Err(CharacterError::MissingField("legacy casting style"));
        }
        let mut aggregate = Self::new(ruleset_id, ruleset_fingerprint);
        aggregate.origin = CharacterOrigin::MigratedLegacy;
        aggregate.identity = CharacterIdentity {
            name: character.name.clone(),
            pronouns: character.pronouns.clone(),
        };
        aggregate.experience = character.experience;
        for (id, score) in [
            ("core.ability.strength", character.abilities.strength),
            ("core.ability.dexterity", character.abilities.dexterity),
            (
                "core.ability.constitution",
                character.abilities.constitution,
            ),
            (
                "core.ability.intelligence",
                character.abilities.intelligence,
            ),
            ("core.ability.wisdom", character.abilities.wisdom),
            ("core.ability.charisma", character.abilities.charisma),
        ] {
            aggregate
                .abilities
                .insert(content_id(id)?, i16::from(score));
        }
        aggregate.insert_legacy_choice("background", vec![character.background.clone()])?;
        aggregate.insert_legacy_choice("study_interest", vec![character.study_interest.clone()])?;
        aggregate.insert_legacy_choice("affiliation", vec![character.affiliation.clone()])?;
        aggregate.insert_legacy_choice(
            "equipment_package",
            vec![character.equipment_package.clone()],
        )?;
        aggregate.insert_legacy_choice("wand", vec![character.wand.clone()])?;
        aggregate.insert_legacy_choice("companion", vec![character.companion.clone()])?;
        aggregate.insert_legacy_choice("traits", character.traits.clone())?;
        aggregate.insert_legacy_choice(
            "casting_style",
            vec![content_id(match character.casting_style {
                crate::CastingStyle::Willpower => "legacy.casting_style.willpower",
                crate::CastingStyle::Technique => "legacy.casting_style.technique",
                crate::CastingStyle::Intellect => "legacy.casting_style.intellect",
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
            })?],
        )?;
        aggregate.classes.push(ClassLevel {
            class_id: content_id(match character.casting_style {
                crate::CastingStyle::Willpower => "legacy.class.willpower",
                crate::CastingStyle::Technique => "legacy.class.technique",
                crate::CastingStyle::Intellect => "legacy.class.intellect",
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
            })?,
            level: character.level,
            hit_die: match character.casting_style {
                crate::CastingStyle::Willpower => 10,
                crate::CastingStyle::Technique => 6,
                crate::CastingStyle::Intellect => 8,
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
            },
        });
        aggregate.proficiencies.insert(
            ProficiencyDomain::Skill,
            character.skill_proficiencies.iter().cloned().collect(),
        );
        aggregate.resources.insert(
            content_id("legacy.resource.hit_points")?,
            CharacterResource {
                current: character.hp,
                maximum: character.hp,
            },
        );
        aggregate
            .inventory
            .push(character.equipment_package.clone());
        aggregate.spellcasting = CharacterSpellcasting {
            casting_ability: Some(content_id(match character.spellcasting.casting_ability {
                crate::Ability::Strength => "core.ability.strength",
                crate::Ability::Dexterity => "core.ability.dexterity",
                crate::Ability::Constitution => "core.ability.constitution",
                crate::Ability::Intelligence => "core.ability.intelligence",
                crate::Ability::Wisdom => "core.ability.wisdom",
                crate::Ability::Charisma => "core.ability.charisma",
            })?),
            known_spells: character.spellcasting.known_spells.clone(),
            bonus_spells: Vec::new(),
            prepared_spells: character.spellcasting.prepared_spells.clone(),
            slots: character
                .spellcasting
                .slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.maximum > 0)
                .map(|(level, slot)| {
                    (
                        u8::try_from(level + 1).unwrap_or(u8::MAX),
                        CharacterResource {
                            current: i32::from(slot.remaining),
                            maximum: i32::from(slot.maximum),
                        },
                    )
                })
                .collect(),
            temporary_slots: BTreeMap::new(),
        };
        aggregate.provenance.insert(
            "legacy.player_character".to_owned(),
            vec![content_id("legacy.migration")?],
        );
        Ok(aggregate)
    }

    /// Migrates legacy source choices and applies matching ruleset options when
    /// their stable IDs are present in the selected catalog.
    ///
    /// A campaign-specific legacy choice that has no matching pack option is
    /// retained under its `legacy.*` category by [`Self::from_legacy`]. This
    /// keeps migration lossless while allowing compatible packs to activate
    /// their declarative effects immediately.
    ///
    /// # Errors
    ///
    /// Returns the same migration or effect error as the underlying aggregate
    /// conversion.
    pub fn from_legacy_with_catalog(
        character: &PlayerCharacter,
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
        catalog: &RulesetCatalog,
    ) -> Result<Self, CharacterError> {
        let mut aggregate = Self::from_legacy(character, ruleset_id, ruleset_fingerprint)?;
        let selected = aggregate
            .selections
            .values()
            .flat_map(|values| values.iter())
            .cloned()
            .collect::<BTreeSet<_>>();
        let legacy_option_ids = character
            .traits
            .iter()
            .cloned()
            .chain(
                [
                    &character.background,
                    &character.study_interest,
                    &character.affiliation,
                    &character.wand,
                    &character.companion,
                ]
                .into_iter()
                .cloned(),
            )
            .collect::<BTreeSet<_>>();
        for option in &catalog.options {
            if selected.contains(&option.id) || legacy_option_ids.contains(&option.id) {
                apply_option(&mut aggregate, option, catalog)?;
                if legacy_option_ids.contains(&option.id) {
                    aggregate
                        .selections
                        .entry(option.category.clone())
                        .or_default()
                        .push(option.id.clone());
                }
            }
        }
        let casting_title = match character.casting_style {
            crate::CastingStyle::Willpower => "Willpower",
            crate::CastingStyle::Technique => "Technique",
            crate::CastingStyle::Intellect => "Intellect",
            crate::CastingStyle::Configured(_) => {
                return Err(CharacterError::MissingField("legacy casting style"));
            }
        };
        for category in &catalog.creation_categories {
            if category.kind != crate::CharacterChoiceKind::Class {
                continue;
            }
            if let Some(option) = category.options.iter().find_map(|option_id| {
                catalog.options.iter().find(|option| {
                    &option.id == option_id && option.title.eq_ignore_ascii_case(casting_title)
                })
            }) {
                apply_option(&mut aggregate, option, catalog)?;
                if let Some(class) = catalog.classes.iter().find(|class| class.id == option.id)
                    && let Some(existing) = aggregate.classes.first_mut()
                {
                    existing.class_id = class.id.clone();
                    existing.hit_die = class.hit_die;
                }
            }
        }
        Ok(aggregate)
    }

    fn insert_legacy_choice(
        &mut self,
        field: &str,
        values: Vec<ContentId>,
    ) -> Result<(), CharacterError> {
        let category = content_id(format!("legacy.choice.{field}"))?;
        self.selections.insert(category, values);
        Ok(())
    }
}
