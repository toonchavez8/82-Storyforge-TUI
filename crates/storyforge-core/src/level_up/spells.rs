//! Apply spell grants and validate spell selections.

use super::{
    BTreeSet, CharacterAggregate, CharacterSpellcasting, ClassMagicProfile, ContentId,
    LevelUpSelection, LevelUpSpellReplacement, MagicCommand, MagicEvent, MagicRules,
    RulesetCatalog, SpellDefinition, ValidatedLevelUp, eligible_bonus_spells,
};

pub(super) fn apply_level_up_spells(
    context: &ValidatedLevelUp<'_>,
    character: &CharacterAggregate,
    ruleset: &RulesetCatalog,
    selection: &LevelUpSelection,
) -> Result<(CharacterSpellcasting, Vec<MagicEvent>), String> {
    if !context.profile.has_spellcasting() {
        return Ok((character.spellcasting.clone(), Vec::new()));
    }
    let mut magic = ruleset
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the character has no casting profile".to_owned())?;
    magic.set_learning_window_open(true);
    let mut spellcasting = character.spellcasting.clone();
    let mut magic_events = Vec::new();

    for replacement in &selection.replacements {
        validate_replacement_levels(
            context.profile,
            replacement,
            &ruleset.spells,
            context.maximum_spell_level,
        )?;
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::ReplaceSpell {
                previous: replacement.previous.clone(),
                replacement: replacement.replacement.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    for spell in &selection.new_cantrips {
        require_spell_level(spell, 0, &ruleset.spells)?;
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    for spell in &selection.new_spells {
        require_spell_level_at_least_one(spell, &ruleset.spells)?;
        let definition = find_spell(spell, &ruleset.spells)?;
        if definition.level > context.maximum_spell_level {
            return Err(format!(
                "spell `{spell}` exceeds the maximum spell level {} available at class level {}",
                context.maximum_spell_level, context.current_level
            ));
        }
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    apply_magic_command(
        &magic,
        &mut spellcasting,
        &MagicCommand::RecalculateSlots {
            character_level: context.current_level,
        },
        &ruleset.spells,
        &mut magic_events,
    )?;
    magic.set_learning_window_open(false);

    let known = spellcasting
        .known_spells
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    spellcasting
        .prepared_spells
        .retain(|spell| known.contains(spell));

    Ok((spellcasting, magic_events))
}

pub(super) fn count_known_spells(
    spellcasting: &CharacterSpellcasting,
    spells: &[SpellDefinition],
) -> Result<(usize, usize), String> {
    let mut seen = BTreeSet::new();
    let mut bonus_seen = BTreeSet::new();
    for spell_id in &spellcasting.bonus_spells {
        if !bonus_seen.insert(spell_id) || !spellcasting.known_spells.contains(spell_id) {
            return Err(format!(
                "bonus spell `{spell_id}` is duplicated or is not known"
            ));
        }
    }
    let mut cantrips = 0;
    let mut leveled = 0;
    for spell_id in &spellcasting.known_spells {
        if !seen.insert(spell_id) {
            return Err(format!("known spell `{spell_id}` appears more than once"));
        }
        let definition = find_spell(spell_id, spells)?;
        if bonus_seen.contains(spell_id) {
            continue;
        }
        if definition.level == 0 {
            cantrips += 1;
        } else {
            leveled += 1;
        }
    }
    Ok((cantrips, leveled))
}

pub(super) fn apply_eligible_bonus_spell_grants(
    character: &mut CharacterAggregate,
    ruleset: &RulesetCatalog,
    magic_events: &mut Vec<MagicEvent>,
) -> Result<(), String> {
    let grants = eligible_bonus_spells(character, ruleset);
    if grants.is_empty() {
        return Ok(());
    }

    let mut magic = ruleset
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the character has no casting profile".to_owned())?;
    magic.set_learning_window_open(true);
    for (source, spell) in grants {
        // A legacy save cannot identify whether an already-known spell was
        // chosen normally or granted automatically. Preserve that choice's
        // old progression and replacement behavior.
        if character.spellcasting.known_spells.contains(&spell) {
            continue;
        }
        magic.grant_bonus_spells(source.clone(), [spell.clone()]);
        let events = magic.handle(
            &character.spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source,
            },
            &ruleset.spells,
        );
        if let [MagicEvent::MagicCommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        magic
            .apply_events(&mut character.spellcasting, &events, &ruleset.spells)
            .map_err(|error| error.to_string())?;
        magic_events.extend(events);
    }
    Ok(())
}

pub(super) fn validate_replacement_levels(
    profile: &ClassMagicProfile,
    replacement: &LevelUpSpellReplacement,
    spells: &[SpellDefinition],
    maximum_spell_level: u8,
) -> Result<(), String> {
    let previous = find_spell(&replacement.previous, spells)?;
    let replacement_spell = find_spell(&replacement.replacement, spells)?;
    if profile.allows_replacement_levels(
        previous.level,
        replacement_spell.level,
        maximum_spell_level,
    ) {
        return Ok(());
    }
    if (previous.level == 0) != (replacement_spell.level == 0) {
        return Err(
            "exchange a cantrip for a cantrip or a leveled spell for a leveled spell".to_owned(),
        );
    }
    if replacement_spell.level > maximum_spell_level {
        return Err(format!(
            "replacement spell `{}` exceeds the maximum spell level {maximum_spell_level} available at this class level",
            replacement.replacement
        ));
    }
    Err("this class does not allow cantrip exchanges at level-up".to_owned())
}

pub(super) fn require_spell_level(
    spell_id: &ContentId,
    expected_level: u8,
    spells: &[SpellDefinition],
) -> Result<(), String> {
    let spell = find_spell(spell_id, spells)?;
    if spell.level != expected_level {
        return Err(format!(
            "spell `{spell_id}` is level {}, expected level {expected_level}",
            spell.level
        ));
    }
    Ok(())
}

pub(super) fn require_spell_level_at_least_one(
    spell_id: &ContentId,
    spells: &[SpellDefinition],
) -> Result<(), String> {
    let spell = find_spell(spell_id, spells)?;
    if spell.level == 0 {
        return Err(format!(
            "spell `{spell_id}` is a cantrip, not a leveled spell"
        ));
    }
    Ok(())
}

pub(super) fn find_spell<'a>(
    spell_id: &ContentId,
    spells: &'a [SpellDefinition],
) -> Result<&'a SpellDefinition, String> {
    spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("spell `{spell_id}` is missing from the active ruleset"))
}

pub(super) fn apply_magic_command(
    rules: &MagicRules,
    spellcasting: &mut CharacterSpellcasting,
    command: &MagicCommand,
    spells: &[SpellDefinition],
    events: &mut Vec<MagicEvent>,
) -> Result<(), String> {
    let generated = rules.handle(spellcasting, command, spells);
    if let [MagicEvent::MagicCommandRejected { reason }] = generated.as_slice() {
        return Err(reason.clone());
    }
    rules
        .apply_events(spellcasting, &generated, spells)
        .map_err(|error| error.to_string())?;
    events.extend(generated);
    Ok(())
}
