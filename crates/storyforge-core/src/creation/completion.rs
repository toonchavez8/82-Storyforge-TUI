//! Validates completed drafts and constructs characters.

use super::{
    Ability, BTreeMap, CastingStyle, CharacterAggregate, CharacterChoiceKind,
    CharacterCreationState, CharacterError, CharacterIdentity, ConfiguredCreationOutcome,
    ContentId, CreationOutcome, CreationStage, PlayerCharacter, ProficiencyDomain, RuleValue,
    RulesetCapabilities, RulesetCatalog, SpellSlotState, SpellcastingState, ability_modifier,
    derive_character, eligible_bonus_spells,
};

/// Validates the draft and builds a permanent [`PlayerCharacter`].
///
/// # Errors
///
/// Returns [`CharacterError`] when the draft is incomplete or contains invalid
/// values.
pub fn complete_character(
    state: &CharacterCreationState,
    opening_scene: ContentId,
) -> Result<CreationOutcome, CharacterError> {
    if state.stage != CreationStage::Complete {
        return Err(CharacterError::MissingField("creation not confirmed"));
    }

    let problems = state.problems();
    if !problems.is_empty() {
        return Err(CharacterError::MissingField("draft has problems"));
    }

    let casting_style = state
        .draft
        .casting_style
        .ok_or(CharacterError::MissingField("casting_style"))?;
    let casting_ability = casting_style.casting_ability();

    let abilities = state
        .draft
        .ability_scores
        .clone()
        .ok_or(CharacterError::MissingField("ability_scores"))?;
    abilities.validate()?;

    let constitution_modifier = ability_modifier(abilities.constitution);
    let hp = i32::from(8 + constitution_modifier);

    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    slots[0] = SpellSlotState {
        remaining: 2,
        maximum: 2,
    };

    let character = PlayerCharacter {
        name: state.draft.name.clone(),
        pronouns: state.draft.pronouns.clone(),
        level: 1,
        experience: 0,
        abilities,
        background: state
            .draft
            .background
            .clone()
            .ok_or(CharacterError::MissingField("background"))?,
        casting_style,
        study_interest: state
            .draft
            .study_interest
            .clone()
            .ok_or(CharacterError::MissingField("study_interest"))?,
        affiliation: state
            .draft
            .affiliation
            .clone()
            .ok_or(CharacterError::MissingField("affiliation"))?,
        equipment_package: state
            .draft
            .equipment_package
            .clone()
            .ok_or(CharacterError::MissingField("equipment_package"))?,
        wand: state
            .draft
            .wand
            .clone()
            .ok_or(CharacterError::MissingField("wand"))?,
        companion: state
            .draft
            .companion
            .clone()
            .ok_or(CharacterError::MissingField("companion"))?,
        traits: state.draft.traits.clone(),
        skill_proficiencies: state.draft.skill_proficiencies.clone(),
        hp,
        spellcasting: SpellcastingState {
            casting_ability,
            known_cantrips: Vec::new(),
            known_spells: Vec::new(),
            prepared_spells: Vec::new(),
            slots,
        },
    };

    Ok(CreationOutcome {
        character,
        opening_scene,
    })
}

/// Builds both character representations from ruleset-configured selections.
///
/// # Errors
///
/// Returns a [`CharacterError`] when creation is not confirmed, a required
/// category is absent, or the selected rules cannot build a valid aggregate.
#[expect(
    clippy::too_many_lines,
    reason = "completion assembles the generic aggregate and compatibility projection together"
)]
pub fn complete_configured_character(
    state: &CharacterCreationState,
    ruleset_id: ContentId,
    ruleset_fingerprint: String,
    catalog: &RulesetCatalog,
    capabilities: &RulesetCapabilities,
    opening_scene: ContentId,
) -> Result<ConfiguredCreationOutcome, CharacterError> {
    if state.stage != CreationStage::Complete {
        return Err(CharacterError::MissingField("creation not confirmed"));
    }
    let scores = state
        .draft
        .ability_scores
        .clone()
        .ok_or(CharacterError::MissingField("ability_scores"))?;
    scores.validate()?;
    let abilities = BTreeMap::from([
        (
            content_id("core.ability.strength")?,
            i16::from(scores.strength),
        ),
        (
            content_id("core.ability.dexterity")?,
            i16::from(scores.dexterity),
        ),
        (
            content_id("core.ability.constitution")?,
            i16::from(scores.constitution),
        ),
        (
            content_id("core.ability.intelligence")?,
            i16::from(scores.intelligence),
        ),
        (content_id("core.ability.wisdom")?, i16::from(scores.wisdom)),
        (
            content_id("core.ability.charisma")?,
            i16::from(scores.charisma),
        ),
    ]);
    let identity = CharacterIdentity {
        name: state.draft.name.trim().to_owned(),
        pronouns: state.draft.pronouns.trim().to_owned(),
    };
    let mut aggregate = CharacterAggregate::from_configured_selections_with_ability_adjustments(
        ruleset_id,
        ruleset_fingerprint,
        identity,
        abilities,
        state.draft.selections.clone(),
        &state.draft.ability_adjustments,
        catalog,
        capabilities,
    )?;
    aggregate.age.initial_years = state.draft.age_years;
    let derived = derive_character(&aggregate, catalog)?;
    aggregate.spellcasting.slots = derived.spell_slots.clone();
    aggregate.resources.extend(derived.resources.clone());
    for (_, spell) in eligible_bonus_spells(&aggregate, catalog) {
        if !aggregate.spellcasting.known_spells.contains(&spell) {
            aggregate.spellcasting.known_spells.push(spell.clone());
            aggregate.spellcasting.bonus_spells.push(spell);
        }
    }

    let selection = |kind| {
        catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == kind)
            .and_then(|category| state.draft.selections.get(&category.id))
            .and_then(|selected| selected.first())
            .cloned()
    };
    let class_id =
        selection(CharacterChoiceKind::Class).ok_or(CharacterError::MissingField("class"))?;
    let class_title = catalog
        .options
        .iter()
        .find(|option| option.id == class_id)
        .map_or("", |option| option.title.as_str());
    if let Some(RuleValue::Id(ability)) = aggregate.extensions.get("core.casting_ability") {
        aggregate.spellcasting.casting_ability = Some(ability.clone());
    }
    let casting_style = if class_title.eq_ignore_ascii_case("Willpower") {
        CastingStyle::Willpower
    } else if class_title.eq_ignore_ascii_case("Technique") {
        CastingStyle::Technique
    } else if class_title.eq_ignore_ascii_case("Intellect") {
        CastingStyle::Intellect
    } else {
        let ability = aggregate
            .spellcasting
            .casting_ability
            .as_ref()
            .and_then(|id| match id.as_str() {
                "core.ability.strength" => Some(Ability::Strength),
                "core.ability.dexterity" => Some(Ability::Dexterity),
                "core.ability.constitution" => Some(Ability::Constitution),
                "core.ability.intelligence" => Some(Ability::Intelligence),
                "core.ability.wisdom" => Some(Ability::Wisdom),
                "core.ability.charisma" => Some(Ability::Charisma),
                _ => None,
            });
        CastingStyle::Configured(ability)
    };
    // The compatibility projection has required IDs for fields absent from many
    // rulesets. The generic aggregate retains the actual selections.
    let absent = content_id("core.selection.none")?;
    let background = selection(CharacterChoiceKind::Background).unwrap_or_else(|| absent.clone());
    let study_interest = selection(CharacterChoiceKind::Subclass).unwrap_or_else(|| absent.clone());
    let affiliation = selection(CharacterChoiceKind::House)
        .or_else(|| selection(CharacterChoiceKind::Species))
        .unwrap_or_else(|| absent.clone());
    let equipment_package =
        selection(CharacterChoiceKind::Equipment).unwrap_or_else(|| absent.clone());
    let wand = selection(CharacterChoiceKind::Wand).unwrap_or_else(|| absent.clone());
    let companion = selection(CharacterChoiceKind::Familiar).unwrap_or(absent);
    let traits = catalog
        .creation_categories
        .iter()
        .filter(|category| category.kind == CharacterChoiceKind::Feat)
        .filter_map(|category| state.draft.selections.get(&category.id))
        .flatten()
        .cloned()
        .collect();
    let skill_proficiencies = aggregate
        .proficiencies
        .get(&ProficiencyDomain::Skill)
        .map_or_else(Vec::new, |skills| skills.iter().cloned().collect());
    let hp_id = content_id("core.derived.max_hit_points")?;
    let hp = derived.values.get(&hp_id).copied().unwrap_or(1).max(1);
    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    for (level, resource) in &derived.spell_slots {
        let Some(index) = usize::from(*level)
            .checked_sub(1)
            .filter(|index| *index < slots.len())
        else {
            continue;
        };
        slots[index] = SpellSlotState {
            remaining: u8::try_from(resource.current.max(0)).unwrap_or(u8::MAX),
            maximum: u8::try_from(resource.maximum.max(0)).unwrap_or(u8::MAX),
        };
    }
    let known_cantrips = aggregate
        .spellcasting
        .known_spells
        .iter()
        .filter(|id| {
            catalog
                .spells
                .iter()
                .any(|spell| &spell.id == *id && spell.level == 0)
        })
        .cloned()
        .collect::<Vec<_>>();
    let known_spells = aggregate
        .spellcasting
        .known_spells
        .iter()
        .filter(|id| {
            catalog
                .spells
                .iter()
                .any(|spell| &spell.id == *id && spell.level > 0)
        })
        .cloned()
        .collect::<Vec<_>>();
    let prepared_spells = if catalog.magic_profiles.iter().any(|profile| {
        profile.class_id == class_id
            && matches!(
                profile.preparation,
                crate::SpellPreparation::Prepared { .. }
            )
    }) {
        Vec::new()
    } else {
        known_spells.clone()
    };
    let character = PlayerCharacter {
        name: aggregate.identity.name.clone(),
        pronouns: aggregate.identity.pronouns.clone(),
        level: aggregate.total_level().max(1),
        experience: aggregate.experience,
        abilities: scores,
        background,
        casting_style,
        study_interest,
        affiliation,
        equipment_package,
        wand,
        companion,
        traits,
        skill_proficiencies,
        hp,
        spellcasting: SpellcastingState {
            casting_ability: casting_style.casting_ability(),
            known_cantrips,
            known_spells,
            prepared_spells,
            slots,
        },
    };

    aggregate.spellcasting.known_spells = character
        .spellcasting
        .known_cantrips
        .iter()
        .chain(&character.spellcasting.known_spells)
        .cloned()
        .collect();
    aggregate
        .spellcasting
        .prepared_spells
        .clone_from(&character.spellcasting.prepared_spells);

    Ok(ConfiguredCreationOutcome {
        character,
        aggregate,
        opening_scene,
    })
}

fn content_id(value: &str) -> Result<ContentId, CharacterError> {
    ContentId::new(value).map_err(|_| CharacterError::MissingField("built-in content ID"))
}
