use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CharacterAggregate, CharacterResource, CharacterSpellcasting, ClassMagicProfile,
    CombatCondition, CombatTarget, ContentId, DiceRoll, FierceSpellProfile, FlexibleCastingAction,
    MetamagicOptionRules, MetamagicTransformation, RulesetCatalog, SpellDefinition, SpellEffect,
};

/// Whether a character casts from spells known or prepares a subset of known spells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellPreparation {
    /// Every known leveled spell is available without a preparation list.
    KnownSpells,
    /// Only leveled spells in the prepared list are available.
    Prepared {
        /// Maximum number of leveled spells that can be prepared.
        capacity: u8,
    },
}

/// Validated spellcasting rules selected from a class and ruleset profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicRules {
    maximum_spell_level: u8,
    preparation: SpellPreparation,
    learning_window_open: bool,
    preparation_window_open: bool,
    spell_grants: BTreeMap<ContentId, BTreeSet<ContentId>>,
    #[serde(default)]
    bonus_spell_grants: BTreeMap<ContentId, BTreeSet<ContentId>>,
    slot_progression: BTreeMap<u8, [u8; 9]>,
    #[serde(default)]
    metamagic_options: BTreeMap<ContentId, MetamagicOptionRules>,
    #[serde(default)]
    known_metamagic: BTreeSet<ContentId>,
    #[serde(default)]
    sorcery_point_resource: Option<ContentId>,
    #[serde(default)]
    fierce_spell: Option<FierceSpellProfile>,
    #[serde(default)]
    class_level: u8,
    #[serde(default)]
    highest_available_spell_slot_level: u8,
}

#[derive(Clone, Copy)]
struct SpellCastIntent<'a> {
    spell_id: &'a ContentId,
    slot_level: Option<u8>,
    character_level: u8,
    free_cast_resource: Option<&'a ContentId>,
    metamagic_options: &'a [ContentId],
    fierce_spell_level_increase: u8,
}

impl MagicRules {
    /// Creates profile-specific magic rules.
    ///
    /// # Errors
    ///
    /// Returns [`MagicError::InvalidMaximumSpellLevel`] when the maximum is
    /// greater than nine.
    pub fn new(maximum_spell_level: u8, preparation: SpellPreparation) -> Result<Self, MagicError> {
        if maximum_spell_level > 9 {
            return Err(MagicError::InvalidMaximumSpellLevel(maximum_spell_level));
        }
        Ok(Self {
            maximum_spell_level,
            preparation,
            learning_window_open: false,
            preparation_window_open: false,
            spell_grants: BTreeMap::new(),
            bonus_spell_grants: BTreeMap::new(),
            slot_progression: BTreeMap::new(),
            metamagic_options: BTreeMap::new(),
            known_metamagic: BTreeSet::new(),
            sorcery_point_resource: None,
            fierce_spell: None,
            class_level: 0,
            highest_available_spell_slot_level: maximum_spell_level,
        })
    }

    /// Builds runtime spell rules from a validated class profile.
    ///
    /// Learning and preparation windows remain closed until the active game
    /// context opens them.
    ///
    /// # Errors
    ///
    /// Returns an error when the maximum spell level or slot progression is
    /// outside the supported range.
    pub fn from_class_profile(profile: &ClassMagicProfile) -> Result<Self, MagicError> {
        let mut rules = Self::new(profile.maximum_spell_level, profile.preparation)?;
        for grant in &profile.spell_grants {
            rules.grant_spells(grant.source.clone(), grant.spells.iter().cloned());
        }
        rules.fierce_spell.clone_from(&profile.fierce_spell);

        let mut levels = BTreeSet::new();
        if profile.class_progression.is_empty() {
            for progression in &profile.slot_progression {
                if !levels.insert(progression.class_level) {
                    return Err(MagicError::InvalidProgression);
                }
                rules.set_slot_progression(progression.class_level, progression.maxima)?;
            }
        } else {
            for progression in &profile.class_progression {
                if !levels.insert(progression.class_level) {
                    return Err(MagicError::InvalidProgression);
                }
                rules.set_slot_progression(progression.class_level, progression.slot_maxima)?;
            }
        }
        Ok(rules)
    }

    /// Returns whether leveled spells are always available or must be prepared.
    #[must_use]
    pub const fn preparation_policy(&self) -> SpellPreparation {
        self.preparation
    }

    /// Returns the Sorcery Point resource configured for the active class.
    #[must_use]
    pub fn sorcery_point_resource(&self) -> Option<&ContentId> {
        self.sorcery_point_resource.as_ref()
    }

    /// Revalidates and applies a recorded magic command through this profile.
    ///
    /// Successful events must exactly match the command regenerated from the
    /// current spellcasting state and supplied spell catalog. Rejected
    /// commands are no-ops and are retained for the event log.
    ///
    /// # Errors
    ///
    /// Returns [`MagicError::InvalidEventSequence`] when the event batch is
    /// malformed, stale, or does not match a command this profile would emit.
    pub fn apply_events(
        &self,
        state: &mut CharacterSpellcasting,
        events: &[MagicEvent],
        spells: &[SpellDefinition],
    ) -> Result<(), MagicError> {
        if matches!(events, [MagicEvent::MagicCommandRejected { .. }]) {
            return Ok(());
        }

        let command = command_from_magic_events(events)?;
        if self.handle(state, &command, spells) != events {
            return Err(MagicError::InvalidEventSequence);
        }

        apply_magic_events(state, events);
        Ok(())
    }

    /// Registers spells that one class, feature, or other source can teach.
    pub fn grant_spells(&mut self, source: ContentId, spells: impl IntoIterator<Item = ContentId>) {
        self.spell_grants.entry(source).or_default().extend(spells);
    }

    /// Registers spells that a source teaches without using a known-spell limit.
    pub fn grant_bonus_spells(
        &mut self,
        source: ContentId,
        spells: impl IntoIterator<Item = ContentId>,
    ) {
        self.bonus_spell_grants
            .entry(source)
            .or_default()
            .extend(spells);
    }

    /// Adds the slot maxima granted at one total character level.
    ///
    /// Array index zero describes first-level slots; index eight describes
    /// ninth-level slots.
    ///
    /// # Errors
    ///
    /// Returns [`MagicError::InvalidProgression`] when a slot level exceeds
    /// this profile's supported maximum or when the progression level is zero.
    pub fn set_slot_progression(
        &mut self,
        character_level: u8,
        maxima: [u8; 9],
    ) -> Result<(), MagicError> {
        if character_level == 0
            || maxima.iter().enumerate().any(|(index, maximum)| {
                *maximum > 0 && index >= usize::from(self.maximum_spell_level)
            })
        {
            return Err(MagicError::InvalidProgression);
        }
        self.slot_progression.insert(character_level, maxima);
        Ok(())
    }

    /// Opens or closes a preparation window supplied by the active game context.
    pub const fn set_preparation_window_open(&mut self, open: bool) {
        self.preparation_window_open = open;
    }

    /// Opens or closes a spell-learning window such as a class-level change.
    pub const fn set_learning_window_open(&mut self, open: bool) {
        self.learning_window_open = open;
    }

    /// Converts one magic intent into serializable events without changing state.
    #[must_use]
    pub fn handle(
        &self,
        state: &CharacterSpellcasting,
        command: &MagicCommand,
        spells: &[SpellDefinition],
    ) -> Vec<MagicEvent> {
        match self.handle_inner(state, command, spells) {
            Ok(events) => events,
            Err(error) => vec![MagicEvent::MagicCommandRejected {
                reason: error.to_string(),
            }],
        }
    }

    fn handle_inner(
        &self,
        state: &CharacterSpellcasting,
        command: &MagicCommand,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        match command {
            MagicCommand::LearnSpell { spell, source } => {
                self.learn_spell(state, spell, source, spells)
            }
            MagicCommand::ReplaceSpell {
                previous,
                replacement,
                source,
            } => self.replace_spell(state, previous, replacement, source, spells),
            MagicCommand::PrepareSpells { spells: requested } => {
                self.prepare_spells(state, requested, spells)
            }
            MagicCommand::RecalculateSlots { character_level } => {
                self.recalculate_slots(state, *character_level)
            }
            MagicCommand::CastSpell {
                spell,
                slot_level,
                character_level,
            } => self.cast_spell(
                state,
                SpellCastIntent {
                    spell_id: spell,
                    slot_level: *slot_level,
                    character_level: *character_level,
                    free_cast_resource: None,
                    metamagic_options: &[],
                    fierce_spell_level_increase: 0,
                },
                spells,
            ),
            MagicCommand::CastSpellWithMetamagic {
                spell,
                slot_level,
                character_level,
                metamagic_options,
            } => self.cast_spell(
                state,
                SpellCastIntent {
                    spell_id: spell,
                    slot_level: *slot_level,
                    character_level: *character_level,
                    free_cast_resource: None,
                    metamagic_options,
                    fierce_spell_level_increase: 0,
                },
                spells,
            ),
            MagicCommand::CastFreeSpell {
                spell,
                resource,
                cast_level,
                character_level,
            } => self.cast_spell(
                state,
                SpellCastIntent {
                    spell_id: spell,
                    slot_level: Some(*cast_level),
                    character_level: *character_level,
                    free_cast_resource: Some(resource),
                    metamagic_options: &[],
                    fierce_spell_level_increase: 0,
                },
                spells,
            ),
            MagicCommand::CastFreeSpellWithMetamagic {
                spell,
                resource,
                cast_level,
                character_level,
                metamagic_options,
            } => self.cast_spell(
                state,
                SpellCastIntent {
                    spell_id: spell,
                    slot_level: Some(*cast_level),
                    character_level: *character_level,
                    free_cast_resource: Some(resource),
                    metamagic_options,
                    fierce_spell_level_increase: 0,
                },
                spells,
            ),
            MagicCommand::CastSpellWithAdjustments { .. } => {
                self.cast_with_adjustments(state, command, spells)
            }
        }
    }

    fn cast_with_adjustments(
        &self,
        state: &CharacterSpellcasting,
        command: &MagicCommand,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        let MagicCommand::CastSpellWithAdjustments {
            spell,
            slot_level,
            free_cast_resource,
            character_level,
            metamagic_options,
            fierce_spell_level_increase,
        } = command
        else {
            return Err(MagicError::InvalidEventSequence);
        };
        self.cast_spell(
            state,
            SpellCastIntent {
                spell_id: spell,
                slot_level: *slot_level,
                character_level: *character_level,
                free_cast_resource: free_cast_resource.as_ref(),
                metamagic_options,
                fierce_spell_level_increase: *fierce_spell_level_increase,
            },
            spells,
        )
    }

    fn learn_spell(
        &self,
        state: &CharacterSpellcasting,
        spell: &ContentId,
        source: &ContentId,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        if !self.learning_window_open {
            return Err(MagicError::LearningWindowClosed);
        }
        let definition = find_spell(spells, spell)?;
        validate_spell_definition(definition, self.maximum_spell_level)?;
        if state.known_spells.contains(spell) {
            return Err(MagicError::SpellAlreadyKnown(spell.clone()));
        }
        let bonus = self
            .bonus_spell_grants
            .get(source)
            .is_some_and(|grants| grants.contains(spell));
        let ordinary = self
            .spell_grants
            .get(source)
            .is_some_and(|grants| grants.contains(spell));
        if !ordinary && !bonus {
            return Err(MagicError::SourceDoesNotGrantSpell {
                spell: spell.clone(),
                source_id: source.clone(),
            });
        }
        Ok(vec![MagicEvent::SpellLearned {
            spell: spell.clone(),
            source: source.clone(),
            bonus,
        }])
    }

    fn replace_spell(
        &self,
        state: &CharacterSpellcasting,
        previous: &ContentId,
        replacement: &ContentId,
        source: &ContentId,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        if !self.learning_window_open {
            return Err(MagicError::LearningWindowClosed);
        }
        if !state.known_spells.contains(previous) {
            return Err(MagicError::SpellNotKnown(previous.clone()));
        }
        if state.bonus_spells.contains(previous) {
            return Err(MagicError::BonusSpellCannotBeReplaced(previous.clone()));
        }
        let definition = find_spell(spells, replacement)?;
        validate_spell_definition(definition, self.maximum_spell_level)?;
        if state.known_spells.contains(replacement) {
            return Err(MagicError::SpellAlreadyKnown(replacement.clone()));
        }
        if !self
            .spell_grants
            .get(source)
            .is_some_and(|grants| grants.contains(replacement))
        {
            return Err(MagicError::SourceDoesNotGrantSpell {
                spell: replacement.clone(),
                source_id: source.clone(),
            });
        }
        Ok(vec![MagicEvent::SpellReplaced {
            previous: previous.clone(),
            replacement: replacement.clone(),
            source: source.clone(),
        }])
    }

    fn prepare_spells(
        &self,
        state: &CharacterSpellcasting,
        requested: &[ContentId],
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        if !self.preparation_window_open {
            return Err(MagicError::PreparationWindowClosed);
        }
        let SpellPreparation::Prepared { capacity } = self.preparation else {
            return Err(MagicError::PreparationNotSupported);
        };
        if requested.len() > usize::from(capacity) {
            return Err(MagicError::PreparationCapacityExceeded {
                capacity,
                requested: requested.len(),
            });
        }
        let mut unique = BTreeSet::new();
        for spell_id in requested {
            if !unique.insert(spell_id) {
                return Err(MagicError::DuplicatePreparedSpell(spell_id.clone()));
            }
            if !state.known_spells.contains(spell_id) {
                return Err(MagicError::SpellNotKnown(spell_id.clone()));
            }
            let definition = find_spell(spells, spell_id)?;
            validate_spell_definition(definition, self.maximum_spell_level)?;
            if definition.level == 0 {
                return Err(MagicError::CantripCannotBePrepared(spell_id.clone()));
            }
        }
        Ok(vec![MagicEvent::PreparedSpellsChanged {
            previous: state.prepared_spells.clone(),
            current: requested.to_vec(),
        }])
    }

    fn recalculate_slots(
        &self,
        state: &CharacterSpellcasting,
        character_level: u8,
    ) -> Result<Vec<MagicEvent>, MagicError> {
        let progression = self
            .slot_progression
            .get(&character_level)
            .ok_or(MagicError::MissingSlotProgression(character_level))?;
        let next = recalculate_slot_resources(&state.slots, progression, self.maximum_spell_level)?;
        Ok(vec![MagicEvent::SpellSlotsRecalculated {
            character_level,
            previous: state.slots.clone(),
            current: next,
        }])
    }

    fn cast_spell(
        &self,
        state: &CharacterSpellcasting,
        intent: SpellCastIntent<'_>,
        spells: &[SpellDefinition],
    ) -> Result<Vec<MagicEvent>, MagicError> {
        let SpellCastIntent {
            spell_id,
            slot_level,
            character_level,
            free_cast_resource,
            metamagic_options,
            fierce_spell_level_increase,
        } = intent;
        if !state.known_spells.contains(spell_id) {
            return Err(MagicError::SpellNotKnown(spell_id.clone()));
        }
        let spell = find_spell(spells, spell_id)?;
        validate_spell_definition(spell, self.maximum_spell_level)?;
        if spell.level > 0
            && matches!(self.preparation, SpellPreparation::Prepared { .. })
            && !state.prepared_spells.contains(spell_id)
        {
            return Err(MagicError::SpellNotPrepared(spell_id.clone()));
        }

        if character_level == 0 {
            return Err(MagicError::InvalidCharacterLevel);
        }
        let (metamagic_cost, metamagic_resource) =
            self.resolve_metamagic(metamagic_options, spell.level)?;
        let (fierce_spell_cost, fierce_effective_level) =
            self.resolve_fierce_spell_cost(spell.level, slot_level, fierce_spell_level_increase)?;
        let sorcery_points_spent = metamagic_cost
            .checked_add(fierce_spell_cost)
            .ok_or(MagicError::MetamagicCostOverflow)?;
        let sorcery_point_resource = if sorcery_points_spent == 0 {
            None
        } else {
            Some(
                metamagic_resource
                    .or_else(|| self.sorcery_point_resource.clone())
                    .ok_or(MagicError::MissingSorceryPointResource)?,
            )
        };
        let mut effects = spell.effects.clone();
        let mut events = Vec::with_capacity(2);
        if spell.level == 0 {
            if slot_level.is_some() {
                return Err(MagicError::CantripDoesNotUseSlots);
            }
            apply_on_hit_cantrip_scaling(&mut effects, character_level);
            for scale in &spell.cantrip_scaling {
                if scale.character_level <= character_level {
                    effects.extend(scale.additional_effects.iter().cloned());
                }
            }
        } else {
            let selected_slot = slot_level.ok_or(MagicError::SlotLevelRequired)?;
            if selected_slot < spell.level || selected_slot > self.maximum_spell_level {
                return Err(MagicError::InvalidSlotLevel {
                    spell_level: spell.level,
                    slot_level: selected_slot,
                    maximum: self.maximum_spell_level,
                });
            }
            let effective_level = fierce_effective_level.unwrap_or(selected_slot);
            if let Some(slot_event) = spend_spell_slot(state, selected_slot, free_cast_resource)? {
                events.push(slot_event);
            }
            apply_slot_upcast(spell, effective_level, &mut effects);
        }
        self.apply_metamagic_transformations(metamagic_options, &mut effects)?;
        events.push(MagicEvent::SpellCastResolved {
            resolution: SpellCastResolution {
                spell: spell_id.clone(),
                slot_level,
                character_level,
                free_cast_resource: free_cast_resource.cloned(),
                metamagic_options: metamagic_options.to_vec(),
                sorcery_point_resource,
                sorcery_points_spent,
                fierce_spell_level_increase,
                effects,
            },
        });
        Ok(events)
    }

    fn apply_metamagic_transformations(
        &self,
        option_ids: &[ContentId],
        effects: &mut [SpellEffect],
    ) -> Result<(), MagicError> {
        for option_id in option_ids {
            let option = self
                .metamagic_options
                .get(option_id)
                .ok_or_else(|| MagicError::MetamagicOptionUnavailable(option_id.clone()))?;
            for transformation in &option.transformations {
                if !apply_metamagic_transformation(*transformation, effects) {
                    return Err(MagicError::MetamagicOptionInapplicable(option_id.clone()));
                }
            }
        }
        Ok(())
    }
}

fn apply_metamagic_transformation(
    transformation: MetamagicTransformation,
    effects: &mut [SpellEffect],
) -> bool {
    match transformation {
        MetamagicTransformation::DoubleConditionDuration {
            minimum_rounds,
            maximum_rounds,
        } => {
            let mut applied = false;
            for effect in effects {
                match effect {
                    SpellEffect::ApplyCondition { rounds, .. } if *rounds >= minimum_rounds => {
                        *rounds = rounds.saturating_mul(2).min(maximum_rounds);
                        applied = true;
                    }
                    SpellEffect::RangedSpellAttack { on_hit, .. } => {
                        applied |= apply_metamagic_transformation(transformation, on_hit);
                    }
                    _ => {}
                }
            }
            applied
        }
    }
}

fn apply_slot_upcast(spell: &SpellDefinition, effective_level: u8, effects: &mut Vec<SpellEffect>) {
    for effect in effects.iter_mut() {
        if let SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_upcast,
            ..
        } = effect
        {
            for step in on_hit_upcast.iter() {
                if step.slot_level <= effective_level {
                    on_hit.extend(step.additional_effects.iter().cloned());
                }
            }
            on_hit_upcast.clear();
        } else if let SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } = effect
        {
            for step in upcast.iter() {
                if step.slot_level <= effective_level {
                    append_save_upcast_effects(on_success, &step.additional_effects);
                    append_save_upcast_effects(on_failure, &step.additional_effects);
                }
            }
            upcast.clear();
        }
    }
    for step in &spell.upcast {
        if step.slot_level <= effective_level {
            effects.extend(step.additional_effects.iter().cloned());
        }
    }
    let mut expanded_effects = Vec::with_capacity(effects.len());
    for mut effect in std::mem::take(effects) {
        let additional_attacks = if let SpellEffect::RangedSpellAttack {
            additional_attacks_upcast,
            ..
        } = &mut effect
        {
            let additional = additional_attacks_upcast
                .iter()
                .filter(|step| step.slot_level <= effective_level)
                .map(|step| usize::from(step.additional_attacks))
                .sum();
            additional_attacks_upcast.clear();
            additional
        } else {
            0
        };
        expanded_effects.extend(std::iter::repeat_n(effect.clone(), additional_attacks));
        expanded_effects.push(effect);
    }
    *effects = expanded_effects;
    let higher_levels = effective_level - spell.level;
    for effect in effects {
        if let SpellEffect::CastingAbilityHealing {
            dice,
            extra_die_per_slot,
            ..
        } = effect
            && let Some(sides) = extra_die_per_slot.take()
            && higher_levels > 0
        {
            if let Some(group) = dice.last_mut()
                && group.sides == sides
                && let Some(count) = group.count.checked_add(higher_levels)
            {
                group.count = count;
            } else {
                dice.push(crate::DiceGroup {
                    count: higher_levels,
                    sides,
                });
            }
        }
    }
}

fn append_save_upcast_effects(branch: &mut Vec<SpellEffect>, additional: &[SpellEffect]) {
    for effect in additional {
        if let SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } = effect
            && let Some(SpellEffect::Damage {
                dice: existing_dice,
                ..
            }) = branch.iter_mut().find(|candidate| {
                matches!(candidate, SpellEffect::Damage { damage_type: current, double_damage_to_magic_resistance: current_trait, .. } if current == damage_type && current_trait == double_damage_to_magic_resistance)
            })
        {
            for group in dice {
                if let Some(existing) = existing_dice.iter_mut().find(|existing| {
                    existing.sides == group.sides
                        && existing.count.checked_add(group.count).is_some()
                }) {
                    existing.count += group.count;
                } else {
                    existing_dice.push(*group);
                }
            }
        } else {
            branch.push(effect.clone());
        }
    }
}

fn apply_on_hit_cantrip_scaling(effects: &mut [SpellEffect], character_level: u8) {
    for effect in effects {
        if let SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_cantrip_scaling,
            ..
        } = effect
        {
            for scale in on_hit_cantrip_scaling.iter() {
                if scale.character_level <= character_level {
                    on_hit.extend(scale.additional_effects.iter().cloned());
                }
            }
            on_hit_cantrip_scaling.clear();
        }
    }
}

impl RulesetCatalog {
    /// Builds the class magic profile for a character with one casting class.
    ///
    /// # Errors
    ///
    /// Returns [`MagicError::MultipleCastingClassesUnsupported`] when the
    /// character has multiple classes and any class uses a configured magic
    /// profile. Class-level slot progression and multiclass casting rules must
    /// be modeled explicitly before these profiles can be combined safely.
    pub fn magic_rules_for_character(
        &self,
        character: &CharacterAggregate,
    ) -> Result<Option<MagicRules>, MagicError> {
        let mut profiles = character.classes.iter().filter_map(|class| {
            self.magic_profiles
                .iter()
                .find(|profile| profile.class_id == class.class_id)
        });
        let Some(profile) = profiles.next() else {
            return Ok(None);
        };
        if character.classes.len() > 1 || profiles.next().is_some() {
            return Err(MagicError::MultipleCastingClassesUnsupported);
        }
        let class = character
            .classes
            .first()
            .ok_or(MagicError::InvalidCharacterLevel)?;
        let mut rules = MagicRules::from_class_profile(profile)?;
        rules.class_level = class.level;
        let slot_maxima = profile
            .class_progression
            .iter()
            .find(|row| row.class_level == class.level)
            .map(|row| &row.slot_maxima)
            .or_else(|| {
                profile
                    .slot_progression
                    .iter()
                    .find(|row| row.class_level == class.level)
                    .map(|row| &row.maxima)
            });
        rules.highest_available_spell_slot_level = slot_maxima.map_or(0, |maxima| {
            maxima
                .iter()
                .enumerate()
                .rev()
                .find_map(|(index, maximum)| {
                    (*maximum > 0)
                        .then(|| u8::try_from(index + 1).ok())
                        .flatten()
                })
                .unwrap_or_default()
        });
        if let Some(category_id) = &profile.metamagic_category {
            rules.known_metamagic = character
                .selections
                .get(category_id)
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            rules.metamagic_options = self
                .options
                .iter()
                .filter(|option| &option.category == category_id)
                .filter_map(|option| {
                    option
                        .metamagic
                        .clone()
                        .map(|metadata| (option.id.clone(), metadata))
                })
                .collect();
        }
        if profile.metamagic_category.is_some()
            || profile.flexible_casting.is_some()
            || profile.fierce_spell.is_some()
        {
            let mut resources = self.resources.iter().filter(|resource| {
                formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
            });
            rules.sorcery_point_resource = resources.next().map(|resource| resource.id.clone());
            if resources.next().is_some() {
                return Err(MagicError::AmbiguousSorceryPointResource);
            }
        }
        if profile
            .fierce_spell
            .as_ref()
            .is_some_and(|fierce| class.level < fierce.minimum_class_level)
        {
            rules.fierce_spell = None;
        }
        Ok(Some(rules))
    }
}

fn formula_uses_sorcery_points(formula: &crate::RuleFormula, class_id: &ContentId) -> bool {
    match formula {
        crate::RuleFormula::ClassMagicProgression(class, crate::ClassMagicValue::SorceryPoints) => {
            class == class_id
        }
        crate::RuleFormula::Add(formulas) | crate::RuleFormula::Multiply(formulas) => formulas
            .iter()
            .any(|formula| formula_uses_sorcery_points(formula, class_id)),
        crate::RuleFormula::Minimum(left, right) | crate::RuleFormula::Maximum(left, right) => {
            formula_uses_sorcery_points(left, class_id)
                || formula_uses_sorcery_points(right, class_id)
        }
        crate::RuleFormula::Constant(_)
        | crate::RuleFormula::AbilityModifier(_)
        | crate::RuleFormula::ProficiencyBonus
        | crate::RuleFormula::TotalLevel
        | crate::RuleFormula::ClassMagicProgression(_, _)
        | crate::RuleFormula::ClassLevel(_)
        | crate::RuleFormula::ClassHitPoints(_)
        | crate::RuleFormula::Derived(_) => false,
    }
}

fn spend_spell_slot(
    state: &CharacterSpellcasting,
    slot_level: u8,
    free_cast_resource: Option<&ContentId>,
) -> Result<Option<MagicEvent>, MagicError> {
    if free_cast_resource.is_some() {
        return Ok(None);
    }
    if let Some(temporary) = state.temporary_slots.get(&slot_level)
        && *temporary > 0
    {
        return Ok(Some(MagicEvent::TemporarySpellSlotSpent {
            level: slot_level,
            previous: *temporary,
            current: temporary - 1,
        }));
    }
    let slot = state
        .slots
        .get(&slot_level)
        .ok_or(MagicError::NoSlotAvailable(slot_level))?;
    validate_resource(*slot)?;
    if slot.current == 0 {
        return Err(MagicError::NoSlotAvailable(slot_level));
    }
    Ok(Some(MagicEvent::SpellSlotSpent {
        level: slot_level,
        previous: slot.current,
        current: slot.current - 1,
    }))
}

impl Default for MagicRules {
    fn default() -> Self {
        Self {
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            learning_window_open: false,
            preparation_window_open: false,
            spell_grants: BTreeMap::new(),
            bonus_spell_grants: BTreeMap::new(),
            slot_progression: BTreeMap::new(),
            metamagic_options: BTreeMap::new(),
            known_metamagic: BTreeSet::new(),
            sorcery_point_resource: None,
            fierce_spell: None,
            class_level: 0,
            highest_available_spell_slot_level: 9,
        }
    }
}

impl MagicRules {
    fn resolve_fierce_spell_cost(
        &self,
        spell_level: u8,
        slot_level: Option<u8>,
        level_increase: u8,
    ) -> Result<(u8, Option<u8>), MagicError> {
        if level_increase == 0 {
            return Ok((0, None));
        }
        let profile = self
            .fierce_spell
            .as_ref()
            .filter(|profile| self.class_level >= profile.minimum_class_level)
            .ok_or(MagicError::FierceSpellUnavailable)?;
        if level_increase > profile.maximum_level_increase {
            return Err(MagicError::InvalidFierceSpellIncrease {
                requested: level_increase,
                maximum: profile.maximum_level_increase,
            });
        }
        if spell_level == 0 {
            return Err(MagicError::FierceSpellCannotModifyCantrip);
        }
        let slot_level = slot_level.ok_or(MagicError::SlotLevelRequired)?;
        let effective = slot_level.checked_add(level_increase).ok_or(
            MagicError::FierceSpellExceedsAvailableSlot {
                effective: u8::MAX,
                maximum: self.highest_available_spell_slot_level,
            },
        )?;
        if effective > self.highest_available_spell_slot_level {
            return Err(MagicError::FierceSpellExceedsAvailableSlot {
                effective,
                maximum: self.highest_available_spell_slot_level,
            });
        }
        let cost = level_increase
            .checked_mul(profile.sorcery_points_per_level)
            .ok_or(MagicError::MetamagicCostOverflow)?;
        Ok((cost, Some(effective)))
    }

    fn resolve_metamagic(
        &self,
        selected: &[ContentId],
        spell_level: u8,
    ) -> Result<(u8, Option<ContentId>), MagicError> {
        let mut unique = BTreeSet::new();
        let mut cost = 0_u8;
        let mut rules = Vec::with_capacity(selected.len());
        for option_id in selected {
            if !unique.insert(option_id) {
                return Err(MagicError::MetamagicOptionRepeated(option_id.clone()));
            }
            if !self.known_metamagic.contains(option_id) {
                return Err(MagicError::MetamagicOptionNotKnown(option_id.clone()));
            }
            let option_rules = self
                .metamagic_options
                .get(option_id)
                .ok_or_else(|| MagicError::MetamagicOptionUnavailable(option_id.clone()))?;
            cost = cost
                .checked_add(option_rules.cost.points_for_spell_level(spell_level))
                .ok_or(MagicError::MetamagicCostOverflow)?;
            rules.push((option_id, option_rules));
        }
        if rules.len() > 2 {
            return Err(MagicError::TooManyMetamagicOptions);
        }
        if let [(first_id, first), (second_id, second)] = rules.as_slice()
            && !first.can_combine_with(first_id, second, second_id)
        {
            return Err(MagicError::MetamagicOptionsCannotCombine {
                first: (*first_id).clone(),
                second: (*second_id).clone(),
            });
        }
        if cost > 0 && self.sorcery_point_resource.is_none() {
            return Err(MagicError::MissingSorceryPointResource);
        }
        let resource = if cost > 0 {
            self.sorcery_point_resource.clone()
        } else {
            None
        };
        Ok((cost, resource))
    }
}

fn command_from_magic_events(events: &[MagicEvent]) -> Result<MagicCommand, MagicError> {
    match events {
        [MagicEvent::SpellLearned { spell, source, .. }] => Ok(MagicCommand::LearnSpell {
            spell: spell.clone(),
            source: source.clone(),
        }),
        [
            MagicEvent::SpellReplaced {
                previous,
                replacement,
                source,
            },
        ] => Ok(MagicCommand::ReplaceSpell {
            previous: previous.clone(),
            replacement: replacement.clone(),
            source: source.clone(),
        }),
        [MagicEvent::PreparedSpellsChanged { current, .. }] => Ok(MagicCommand::PrepareSpells {
            spells: current.clone(),
        }),
        [
            MagicEvent::SpellSlotsRecalculated {
                character_level, ..
            },
        ] => Ok(MagicCommand::RecalculateSlots {
            character_level: *character_level,
        }),
        [MagicEvent::SpellCastResolved { resolution }]
            if resolution.free_cast_resource.is_some() =>
        {
            cast_command_from_resolution(resolution)
        }
        [MagicEvent::SpellCastResolved { resolution }]
        | [
            MagicEvent::SpellSlotSpent { .. } | MagicEvent::TemporarySpellSlotSpent { .. },
            MagicEvent::SpellCastResolved { resolution },
        ] => cast_command_from_resolution(resolution),
        _ => Err(MagicError::InvalidEventSequence),
    }
}

fn cast_command_from_resolution(
    resolution: &SpellCastResolution,
) -> Result<MagicCommand, MagicError> {
    if resolution.fierce_spell_level_increase > 0 {
        return Ok(MagicCommand::CastSpellWithAdjustments {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
        });
    }
    if let Some(resource) = &resolution.free_cast_resource {
        let cast_level = resolution
            .slot_level
            .ok_or(MagicError::InvalidEventSequence)?;
        if resolution.metamagic_options.is_empty() {
            Ok(MagicCommand::CastFreeSpell {
                spell: resolution.spell.clone(),
                resource: resource.clone(),
                cast_level,
                character_level: resolution.character_level,
            })
        } else {
            Ok(MagicCommand::CastFreeSpellWithMetamagic {
                spell: resolution.spell.clone(),
                resource: resource.clone(),
                cast_level,
                character_level: resolution.character_level,
                metamagic_options: resolution.metamagic_options.clone(),
            })
        }
    } else if resolution.metamagic_options.is_empty() {
        Ok(MagicCommand::CastSpell {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
        })
    } else {
        Ok(MagicCommand::CastSpellWithMetamagic {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            metamagic_options: resolution.metamagic_options.clone(),
        })
    }
}

/// A typed request to learn, prepare, cast, or refresh spell slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicCommand {
    /// Learn a spell when the named class or feature grants it.
    LearnSpell {
        /// Spell to learn.
        spell: ContentId,
        /// Content source that grants this spell.
        source: ContentId,
    },
    /// Replace one known spell during a profile-authorized learning window.
    ReplaceSpell {
        /// Known spell to forget.
        previous: ContentId,
        /// Granted replacement spell.
        replacement: ContentId,
        /// Content source that grants the replacement.
        source: ContentId,
    },
    /// Replace the prepared leveled-spell list.
    PrepareSpells {
        /// Known leveled spells to prepare.
        spells: Vec<ContentId>,
    },
    /// Recalculate slot maxima after a level change.
    RecalculateSlots {
        /// New total character level.
        character_level: u8,
    },
    /// Cast a known spell at its base level or a chosen higher slot.
    CastSpell {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
    },
    /// Cast a known spell at a feature-granted level without spending a slot.
    ///
    /// The root game engine verifies the selected option and available
    /// resource before accepting this request.
    CastFreeSpell {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to scale the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
    },
    /// Cast a known spell with learned Metamagic options.
    CastSpellWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },
    /// Cast a feature-granted spell with Metamagic and no slot.
    CastFreeSpellWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to scale the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },
    /// Cast a spell with a feature-granted level increase and optional
    /// Metamagic, preserving the selected slot or free-cast use.
    CastSpellWithAdjustments {
        /// Spell to cast.
        spell: ContentId,
        /// Slot level consumed, or the level of a free cast.
        slot_level: Option<u8>,
        /// Free-cast use consumed instead of a slot, when applicable.
        free_cast_resource: Option<ContentId>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
        /// Effective spell-level increase granted by Fierce Spell.
        fierce_spell_level_increase: u8,
    },
}

/// Events produced by [`MagicRules::handle`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicEvent {
    /// A ruleset-granted spell became known.
    SpellLearned {
        /// Spell learned.
        spell: ContentId,
        /// Source that granted it.
        source: ContentId,
        /// Whether the spell is excluded from the class's known-spell limit.
        #[serde(default)]
        bonus: bool,
    },
    /// A known spell was replaced during an authorized progression window.
    SpellReplaced {
        /// Spell removed from the known list.
        previous: ContentId,
        /// Spell added to the known list.
        replacement: ContentId,
        /// Source that granted the replacement.
        source: ContentId,
    },
    /// Prepared leveled spells were atomically replaced.
    PreparedSpellsChanged {
        /// Prepared list before the command.
        previous: Vec<ContentId>,
        /// Prepared list after the command.
        current: Vec<ContentId>,
    },
    /// Slot capacities were recalculated while preserving spent slots.
    SpellSlotsRecalculated {
        /// Character level used to select the slot progression.
        #[serde(default)]
        character_level: u8,
        /// Slot resources before recalculation.
        previous: BTreeMap<u8, CharacterResource>,
        /// Slot resources after recalculation.
        current: BTreeMap<u8, CharacterResource>,
    },
    /// One slot was spent by a leveled spell cast.
    SpellSlotSpent {
        /// Slot level spent.
        level: u8,
        /// Remaining slots before the cast.
        previous: i32,
        /// Remaining slots after the cast.
        current: i32,
    },
    /// One temporary slot was spent by a leveled spell cast.
    TemporarySpellSlotSpent {
        /// Slot level spent.
        level: u8,
        /// Remaining temporary slots before the cast.
        previous: u8,
        /// Remaining temporary slots after the cast.
        current: u8,
    },
    /// A cast resolved to the effects shown to the player before confirmation.
    SpellCastResolved {
        /// Resolved cast and all scaling effects.
        resolution: SpellCastResolution,
    },
    /// A command failed before changing spellcasting state.
    MagicCommandRejected {
        /// Human-readable rejection reason.
        reason: String,
    },
}

/// The effect plan for one cantrip or leveled spell cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCastResolution {
    /// Spell that resolved.
    pub spell: ContentId,
    /// Slot level used, or `None` for a cantrip.
    pub slot_level: Option<u8>,
    /// Character level used to select cantrip scaling.
    pub character_level: u8,
    /// Resource spent instead of a spell slot for a feature-granted cast.
    #[serde(default)]
    pub free_cast_resource: Option<ContentId>,
    /// Learned Metamagic options applied to this spell.
    #[serde(default)]
    pub metamagic_options: Vec<ContentId>,
    /// Sorcery Point resource consumed by Metamagic, when applicable.
    #[serde(default)]
    pub sorcery_point_resource: Option<ContentId>,
    /// Sorcery Points spent on Metamagic and feature-granted adjustments.
    #[serde(default)]
    pub sorcery_points_spent: u8,
    /// Levels added to the selected cast level by Fierce Spell.
    #[serde(default)]
    pub fierce_spell_level_increase: u8,
    /// Base and threshold effects in application order.
    pub effects: Vec<SpellEffect>,
}

impl SpellCastResolution {
    /// Returns the effective spell level after slot selection and Fierce Spell.
    #[must_use]
    pub const fn effective_spell_level(&self) -> u8 {
        match self.slot_level {
            Some(level) => level.saturating_add(self.fierce_spell_level_increase),
            None => 0,
        }
    }
}

/// Audited state transition for one Flexible Casting conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlexibleCastingResolution {
    /// Conversion requested by the player.
    pub action: FlexibleCastingAction,
    /// Sorcery Point pool changed by the conversion.
    pub sorcery_point_resource: ContentId,
    /// Sorcery Point value before the conversion.
    pub previous_sorcery_points: CharacterResource,
    /// Sorcery Point value after the conversion.
    pub current_sorcery_points: CharacterResource,
    /// Permanent slots before the conversion.
    pub previous_spell_slots: BTreeMap<u8, CharacterResource>,
    /// Permanent slots after the conversion.
    pub current_spell_slots: BTreeMap<u8, CharacterResource>,
    /// Temporary slots before the conversion.
    pub previous_temporary_slots: BTreeMap<u8, u8>,
    /// Temporary slots after the conversion.
    pub current_temporary_slots: BTreeMap<u8, u8>,
    /// Pool used when converting a slot into Sorcery Points.
    pub converted_slot_source: Option<FlexibleCastingSlotSource>,
}

/// Identifies which slot pool supplied a Flexible Casting conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexibleCastingSlotSource {
    /// A spell slot granted by the character's class progression.
    Permanent,
    /// A slot created by Flexible Casting and lost on a long rest.
    Temporary,
}

/// One validated spell cast that applies effects to a selected game target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetedSpellCast {
    /// Target selected for effects that need a combatant.
    pub target: CombatTarget,
    /// Condition selected for a one-condition cure effect, if any.
    #[serde(default)]
    pub condition_to_remove: Option<ContentId>,
    /// Spellcasting events generated by the active profile.
    pub magic_events: Vec<MagicEvent>,
    /// Applied effects in the same order as the spell's resolved effect plan.
    pub applications: Vec<SpellEffectApplication>,
}

/// State transition produced by one typed spell effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellEffectApplication {
    /// Hit points changed after a damage roll.
    Damage {
        /// Combatant affected by the damage.
        target: CombatTarget,
        /// Damage type attached to the spell effect.
        damage_type: ContentId,
        /// Recorded damage roll.
        roll: DiceRoll,
        /// Damage multiplier applied for a typed target trait.
        #[serde(default = "default_spell_damage_multiplier")]
        damage_multiplier: u8,
        /// Whether a successful saving throw halved the rolled damage.
        #[serde(default)]
        half_damage: bool,
        /// Hit points before damage.
        previous_hit_points: i32,
        /// Hit points after damage.
        current_hit_points: i32,
    },
    /// Ranged spell attack and effects that followed a successful hit.
    RangedSpellAttack {
        /// Recorded spell attack roll.
        roll: DiceRoll,
        /// Defense tested by the attack.
        target_ac: u8,
        /// Whether the attack hit.
        hit: bool,
        /// Applied effects from the spell's on-hit list.
        on_hit: Vec<SpellEffectApplication>,
    },
    /// Saving throw and the effects selected by its result.
    SavingThrow {
        /// Recorded target save roll.
        roll: DiceRoll,
        /// Caster's save DC at cast time.
        dc: u8,
        /// Whether a condition caused the target to fail automatically.
        #[serde(default)]
        auto_failed: bool,
        /// Whether the target met or exceeded the DC.
        success: bool,
        /// Applied effects from the selected outcome branch.
        effects: Vec<SpellEffectApplication>,
    },
    /// Hit points changed after a healing roll.
    Healing {
        /// Combatant affected by the healing.
        target: CombatTarget,
        /// Recorded healing roll.
        roll: DiceRoll,
        /// Hit points before healing.
        previous_hit_points: i32,
        /// Hit points after healing.
        current_hit_points: i32,
    },
    /// A named combat condition was added or removed.
    ConditionsChanged {
        /// Combatant whose condition list changed.
        target: CombatTarget,
        /// Condition affected by the spell.
        condition: ContentId,
        /// Conditions before the effect.
        previous: Vec<CombatCondition>,
        /// Conditions after the effect.
        current: Vec<CombatCondition>,
    },
    /// Optional one-condition cure resolved against the current duel state.
    ConditionCureResolved {
        /// Combatant whose condition list was inspected.
        target: CombatTarget,
        /// Selected condition removed, or `None` when no cure was selected.
        condition: Option<ContentId>,
        /// Duel conditions before the effect, or `None` outside a duel.
        previous: Option<Vec<CombatCondition>>,
        /// Duel conditions after the effect, or `None` outside a duel.
        current: Option<Vec<CombatCondition>>,
    },
    /// Knockback changed the distance recorded for the duel opponent.
    KnockbackResolved {
        /// Combatant pushed away from the caster.
        target: CombatTarget,
        /// Distance added by this effect.
        pushed_feet: u16,
        /// Duel separation before the effect.
        previous_distance_feet: u16,
        /// Duel separation after the effect.
        current_distance_feet: u16,
    },
    /// A character resource was restored.
    ResourceRestored {
        /// Resource definition changed by the effect.
        resource: ContentId,
        /// Value before restoration.
        previous: CharacterResource,
        /// Value after restoration.
        current: CharacterResource,
    },
    /// A story flag was changed by the spell.
    SceneFlagChanged {
        /// Story flag key.
        key: String,
        /// Previous value, or `None` when the flag did not exist.
        previous: Option<i32>,
        /// Value after the effect.
        current: i32,
    },
}

const fn default_spell_damage_multiplier() -> u8 {
    1
}

/// Applies already validated magic events in their recorded order.
pub fn apply_magic_events(state: &mut CharacterSpellcasting, events: &[MagicEvent]) {
    for event in events {
        match event {
            MagicEvent::SpellLearned { spell, bonus, .. } => {
                if !state.known_spells.contains(spell) {
                    state.known_spells.push(spell.clone());
                }
                if *bonus && !state.bonus_spells.contains(spell) {
                    state.bonus_spells.push(spell.clone());
                }
            }
            MagicEvent::SpellReplaced {
                previous,
                replacement,
                ..
            } => {
                if let Some(index) = state
                    .known_spells
                    .iter()
                    .position(|spell| spell == previous)
                {
                    state.known_spells[index] = replacement.clone();
                }
                state.bonus_spells.retain(|spell| spell != previous);
                state.prepared_spells.retain(|spell| spell != previous);
            }
            MagicEvent::PreparedSpellsChanged { current, .. } => {
                state.prepared_spells.clone_from(current);
            }
            MagicEvent::SpellSlotsRecalculated { current, .. } => {
                state.slots.clone_from(current);
            }
            MagicEvent::SpellSlotSpent { level, current, .. } => {
                if let Some(slot) = state.slots.get_mut(level) {
                    slot.current = *current;
                }
            }
            MagicEvent::TemporarySpellSlotSpent { level, current, .. } => {
                if *current == 0 {
                    state.temporary_slots.remove(level);
                } else {
                    state.temporary_slots.insert(*level, *current);
                }
            }
            MagicEvent::SpellCastResolved { .. } | MagicEvent::MagicCommandRejected { .. } => {}
        }
    }
}

/// Failures reported by magic command validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MagicError {
    /// A rules profile declared a spell level above the supported ninth level.
    #[error("maximum spell level {0} exceeds the supported level 9")]
    InvalidMaximumSpellLevel(u8),
    /// A slot progression is invalid for the configured profile.
    #[error("spell-slot progression contains an unsupported level")]
    InvalidProgression,
    /// The profile does not yet define how multiple casting classes combine.
    #[error("spellcasting for multiclass characters is not configured")]
    MultipleCastingClassesUnsupported,
    /// Spell content or scaling thresholds are malformed.
    #[error("spell definition `{0}` has invalid level or scaling data")]
    InvalidSpellDefinition(ContentId),
    /// A requested spell does not exist in the loaded ruleset.
    #[error("spell `{0}` is not defined by the loaded ruleset")]
    SpellNotFound(ContentId),
    /// A source does not grant the requested spell.
    #[error("source `{source_id}` does not grant spell `{spell}`")]
    SourceDoesNotGrantSpell {
        /// Requested spell.
        spell: ContentId,
        /// Supplied source.
        source_id: ContentId,
    },
    /// A spell is already in the known-spell list.
    #[error("spell `{0}` is already known")]
    SpellAlreadyKnown(ContentId),
    /// An automatically granted spell cannot be replaced by class progression.
    #[error("bonus spell `{0}` cannot be replaced")]
    BonusSpellCannotBeReplaced(ContentId),
    /// Learning or replacement was attempted outside an authorized window.
    #[error("spells can only be learned or replaced when the active rules allow it")]
    LearningWindowClosed,
    /// The profile casts all known spells and does not prepare a list.
    #[error("the active profile casts spells known and does not prepare spells")]
    PreparationNotSupported,
    /// Preparation was attempted outside an allowed context.
    #[error("spells can only be prepared at an allowed rest or location")]
    PreparationWindowClosed,
    /// The requested list is larger than the configured preparation limit.
    #[error("prepared list has {requested} spells, capacity is {capacity}")]
    PreparationCapacityExceeded {
        /// Maximum prepared leveled spells.
        capacity: u8,
        /// Requested prepared spells.
        requested: usize,
    },
    /// A cantrip was placed in a leveled-spell preparation list.
    #[error("cantrip `{0}` is always available and cannot be prepared")]
    CantripCannotBePrepared(ContentId),
    /// A preparation request repeated a spell ID.
    #[error("spell `{0}` appears more than once in the prepared list")]
    DuplicatePreparedSpell(ContentId),
    /// A requested spell is not known.
    #[error("spell `{0}` is not known")]
    SpellNotKnown(ContentId),
    /// A prepared caster attempted to cast an unprepared leveled spell.
    #[error("spell `{0}` is not prepared")]
    SpellNotPrepared(ContentId),
    /// A spell slot was unavailable or exhausted.
    #[error("no spell slot of level {0} is available")]
    NoSlotAvailable(u8),
    /// A character level has no configured slot progression.
    #[error("no slot progression is configured for character level {0}")]
    MissingSlotProgression(u8),
    /// A leveled spell requires a slot selection.
    #[error("a leveled spell requires a slot level")]
    SlotLevelRequired,
    /// A selected slot cannot cast the requested spell.
    #[error(
        "spell level {spell_level} cannot use slot {slot_level}; maximum supported is {maximum}"
    )]
    InvalidSlotLevel {
        /// Spell's base level.
        spell_level: u8,
        /// Selected slot level.
        slot_level: u8,
        /// Ruleset maximum.
        maximum: u8,
    },
    /// A cantrip must not spend a slot.
    #[error("cantrips do not use spell slots")]
    CantripDoesNotUseSlots,
    /// Character level zero cannot resolve a spell cast.
    #[error("character level must be at least one to cast a spell")]
    InvalidCharacterLevel,
    /// A cast selected an option not learned by this character.
    #[error("Metamagic option `{0}` is not known by this character")]
    MetamagicOptionNotKnown(ContentId),
    /// A learned option lacks runtime cost and pairing metadata.
    #[error("Metamagic option `{0}` has no runtime rules")]
    MetamagicOptionUnavailable(ContentId),
    /// A selected transformation has no eligible typed spell effect.
    #[error("Metamagic option `{0}` cannot apply to this spell's typed effects")]
    MetamagicOptionInapplicable(ContentId),
    /// The same Metamagic option was requested more than once.
    #[error("Metamagic option `{0}` was selected more than once")]
    MetamagicOptionRepeated(ContentId),
    /// More than two options were selected for one spell.
    #[error("no more than two Metamagic options can apply to one spell")]
    TooManyMetamagicOptions,
    /// Two selected Metamagic options are not configured as a valid pair.
    #[error("Metamagic options `{first}` and `{second}` cannot be combined")]
    MetamagicOptionsCannotCombine {
        /// First selected option.
        first: ContentId,
        /// Second selected option.
        second: ContentId,
    },
    /// Total cost exceeded the supported cost range.
    #[error("Metamagic Sorcery Point cost exceeds the supported range")]
    MetamagicCostOverflow,
    /// A ruleset with Metamagic selections has no Sorcery Point resource.
    #[error("this cast adjustment requires a configured Sorcery Point resource")]
    MissingSorceryPointResource,
    /// Fierce Spell is not granted or has not reached its class-level unlock.
    #[error("Fierce Spell is unavailable for the active class or level")]
    FierceSpellUnavailable,
    /// The requested Fierce Spell increase exceeds the class feature's limit.
    #[error("Fierce Spell cannot increase the cast by {requested} levels; maximum is {maximum}")]
    InvalidFierceSpellIncrease {
        /// Requested increase.
        requested: u8,
        /// Profiled increase limit.
        maximum: u8,
    },
    /// Fierce Spell cannot raise a cantrip, which does not use a spell slot.
    #[error("Fierce Spell cannot increase a cantrip's level")]
    FierceSpellCannotModifyCantrip,
    /// The increased spell level exceeds the highest level of spell slot available.
    #[error(
        "Fierce Spell raises the cast to level {effective}, above the highest available slot level {maximum}"
    )]
    FierceSpellExceedsAvailableSlot {
        /// Resulting effective spell level.
        effective: u8,
        /// Highest available slot level.
        maximum: u8,
    },
    /// More than one resource is configured as this class's Sorcery Point pool.
    #[error("multiple resources are configured as the class's Sorcery Point pool")]
    AmbiguousSorceryPointResource,
    /// A spell effect does not match the active root exploration context.
    #[error("this spell effect requires a combat target or a dedicated resolution context")]
    UnsupportedEffectContext,
    /// The generic root cast command cannot resolve spells during combat.
    #[error("spells in an active encounter must use a combat action")]
    CombatEncounterActive,
    /// Adding a spell effect to a story flag exceeded the supported integer range.
    #[error("spell effect overflows story flag `{0}`")]
    SceneFlagOverflow(String),
    /// A saved resource has negative values or current above maximum.
    #[error("spellcasting resource has invalid current or maximum values")]
    InvalidResource,
    /// An event batch is malformed, stale, or inconsistent with the rules.
    #[error("magic event batch does not match the current character and rules")]
    InvalidEventSequence,
}

fn find_spell<'a>(
    spells: &'a [SpellDefinition],
    id: &ContentId,
) -> Result<&'a SpellDefinition, MagicError> {
    spells
        .iter()
        .find(|spell| &spell.id == id)
        .ok_or_else(|| MagicError::SpellNotFound(id.clone()))
}

fn validate_spell_definition(
    spell: &SpellDefinition,
    maximum_spell_level: u8,
) -> Result<(), MagicError> {
    let invalid_effect = !spell.has_valid_effects();
    if spell.level > maximum_spell_level || spell.level > 9 || invalid_effect {
        return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
    }
    if spell.level == 0 {
        if !spell.upcast.is_empty()
            || spell
                .cantrip_scaling
                .iter()
                .any(|scale| scale.character_level == 0)
            || spell
                .cantrip_scaling
                .windows(2)
                .any(|pair| pair[0].character_level >= pair[1].character_level)
        {
            return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
        }
    } else if !spell.cantrip_scaling.is_empty()
        || spell
            .upcast
            .iter()
            .any(|step| step.slot_level <= spell.level || step.slot_level > maximum_spell_level)
        || spell
            .upcast
            .windows(2)
            .any(|pair| pair[0].slot_level >= pair[1].slot_level)
    {
        return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
    }
    Ok(())
}

fn validate_resource(resource: CharacterResource) -> Result<(), MagicError> {
    if resource.current < 0 || resource.maximum < 0 || resource.current > resource.maximum {
        Err(MagicError::InvalidResource)
    } else {
        Ok(())
    }
}

fn recalculate_slot_resources(
    current: &BTreeMap<u8, CharacterResource>,
    maxima: &[u8; 9],
    maximum_spell_level: u8,
) -> Result<BTreeMap<u8, CharacterResource>, MagicError> {
    let mut next = BTreeMap::new();
    for (index, maximum) in maxima
        .iter()
        .take(usize::from(maximum_spell_level))
        .enumerate()
    {
        let level = u8::try_from(index + 1).map_err(|_| MagicError::InvalidProgression)?;
        let previous = current.get(&level).copied().unwrap_or(CharacterResource {
            current: 0,
            maximum: 0,
        });
        validate_resource(previous)?;
        let spent = previous.maximum - previous.current;
        let maximum = i32::from(*maximum);
        if maximum > 0 {
            next.insert(
                level,
                CharacterResource {
                    current: (maximum - spent).max(0),
                    maximum,
                },
            );
        }
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        MagicCommand, MagicError, MagicEvent, MagicRules, SpellPreparation, apply_magic_events,
    };
    use crate::{
        CantripScale, CharacterAggregate, CharacterResource, CharacterSpellcasting, ClassLevel,
        ClassMagicProfile, ClassMagicProgression, ContentId, DiceGroup, DiceRoll, DiceRollRequest,
        FierceSpellProfile, MetamagicOptionRules, MetamagicPointCost, MetamagicTransformation,
        RollMode, RolledDie, RulesetCatalog, SpellDefinition, SpellEffect, SpellEffectApplication,
        SpellGrant, SpellUpcastStep,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    #[test]
    fn old_targeted_spell_cast_event_defaults_to_no_condition_cure() {
        let cast: crate::TargetedSpellCast =
            ron::from_str("(target: Player, magic_events: [], applications: [])")
                .expect("old targeted spell cast payload should deserialize");

        assert_eq!(cast.condition_to_remove, None);
    }

    fn spell(id_value: &str, level: u8) -> SpellDefinition {
        SpellDefinition {
            id: id(id_value),
            title: id_value.to_owned(),
            level,
            school: "test".to_owned(),
            description: String::new(),
            effects: Vec::new(),
            casting: crate::SpellCasting::default(),
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        }
    }

    #[test]
    fn metamagic_costs_use_fixed_or_base_spell_level_rules() {
        assert_eq!(MetamagicPointCost::Fixed(3).points_for_spell_level(0), 3);
        assert_eq!(
            MetamagicPointCost::SpellLevelMinimumOne.points_for_spell_level(0),
            1
        );
        assert_eq!(
            MetamagicPointCost::SpellLevelMinimumOne.points_for_spell_level(4),
            4
        );
    }

    #[test]
    fn metamagic_pairing_requires_a_declared_distinct_option() {
        let empowered_id = id("ww.metamagic.empowered-spell");
        let quickened_id = id("ww.metamagic.quickened-spell");
        let careful_id = id("ww.metamagic.careful-spell");
        let empowered = MetamagicOptionRules {
            cost: MetamagicPointCost::Fixed(1),
            compatible_with: vec![quickened_id.clone()],
            transformations: Vec::new(),
        };
        let quickened = MetamagicOptionRules {
            cost: MetamagicPointCost::Fixed(2),
            compatible_with: Vec::new(),
            transformations: Vec::new(),
        };
        let careful = MetamagicOptionRules {
            cost: MetamagicPointCost::Fixed(1),
            compatible_with: Vec::new(),
            transformations: Vec::new(),
        };

        assert!(empowered.can_combine_with(&empowered_id, &quickened, &quickened_id));
        assert!(!quickened.can_combine_with(&quickened_id, &careful, &careful_id));
        assert!(!empowered.can_combine_with(&empowered_id, &empowered, &empowered_id));
    }

    #[test]
    fn cast_metamagic_uses_learned_options_pair_rules_and_base_spell_costs() {
        let resource = id("ww.resource.sorcery-points");
        let mut magic = rules(SpellPreparation::KnownSpells);
        magic.known_metamagic = [
            id("ww.metamagic.empowered-spell"),
            id("ww.metamagic.twinned-spell"),
        ]
        .into();
        magic.metamagic_options = [
            (
                id("ww.metamagic.empowered-spell"),
                MetamagicOptionRules {
                    cost: MetamagicPointCost::Fixed(1),
                    compatible_with: vec![id("ww.metamagic.twinned-spell")],
                    transformations: Vec::new(),
                },
            ),
            (
                id("ww.metamagic.twinned-spell"),
                MetamagicOptionRules {
                    cost: MetamagicPointCost::SpellLevelMinimumOne,
                    compatible_with: Vec::new(),
                    transformations: Vec::new(),
                },
            ),
        ]
        .into();
        magic.sorcery_point_resource = Some(resource.clone());

        assert_eq!(
            magic
                .resolve_metamagic(
                    &[
                        id("ww.metamagic.empowered-spell"),
                        id("ww.metamagic.twinned-spell"),
                    ],
                    3,
                )
                .expect("declared pair is valid"),
            (4, Some(resource))
        );
        assert_eq!(
            magic.resolve_metamagic(&[id("ww.metamagic.twinned-spell")], 0),
            Ok((1, Some(id("ww.resource.sorcery-points"))))
        );
        assert!(matches!(
            magic.resolve_metamagic(&[id("ww.metamagic.unknown")], 1),
            Err(MagicError::MetamagicOptionNotKnown(_))
        ));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the replay fixture verifies slot upcasts, duration changes, and forged-event rejection together"
    )]
    fn extended_spell_doubles_eligible_condition_durations_after_upcasting_and_replays() {
        let spell_id = id("test.spell.stupefy");
        let condition_id = id("test.condition.unconscious");
        let extended_id = id("ww.metamagic.extended-spell");
        let resource_id = id("ww.resource.sorcery-points");
        let mut stupefy = spell("test.spell.stupefy", 1);
        stupefy.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::ApplyCondition {
                ends_on_save: None,
                condition: condition_id.clone(),
                rounds: 100,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: vec![
                SpellUpcastStep {
                    slot_level: 3,
                    additional_effects: vec![SpellEffect::ApplyCondition {
                        ends_on_save: None,
                        condition: condition_id.clone(),
                        rounds: 600,
                    }],
                },
                SpellUpcastStep {
                    slot_level: 4,
                    additional_effects: vec![SpellEffect::ApplyCondition {
                        ends_on_save: None,
                        condition: condition_id,
                        rounds: 4_800,
                    }],
                },
            ],
            additional_attacks_upcast: Vec::new(),
        }];
        let spells = [stupefy];
        let mut magic = rules(SpellPreparation::KnownSpells);
        magic.known_metamagic.insert(extended_id.clone());
        magic.sorcery_point_resource = Some(resource_id.clone());
        magic.metamagic_options.insert(
            extended_id.clone(),
            MetamagicOptionRules {
                cost: MetamagicPointCost::Fixed(1),
                compatible_with: Vec::new(),
                transformations: vec![MetamagicTransformation::DoubleConditionDuration {
                    minimum_rounds: 10,
                    maximum_rounds: 14_400,
                }],
            },
        );
        let mut state = CharacterSpellcasting {
            known_spells: vec![spell_id.clone()],
            slots: [(1, 1), (3, 1), (4, 1)]
                .into_iter()
                .map(|(level, uses)| {
                    (
                        level,
                        CharacterResource {
                            current: uses,
                            maximum: uses,
                        },
                    )
                })
                .collect(),
            ..CharacterSpellcasting::default()
        };

        for (slot_level, expected_durations) in [
            (1, vec![200]),
            (3, vec![200, 1_200]),
            (4, vec![200, 1_200, 9_600]),
        ] {
            let command = MagicCommand::CastSpellWithMetamagic {
                spell: spell_id.clone(),
                slot_level: Some(slot_level),
                character_level: 1,
                metamagic_options: vec![extended_id.clone()],
            };
            let events = magic.handle(&state, &command, &spells);
            let resolution = events.iter().find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            });
            let Some(resolution) = resolution else {
                panic!("cast should resolve: {events:?}");
            };
            assert_eq!(resolution.sorcery_points_spent, 1);
            assert_eq!(resolution.sorcery_point_resource, Some(resource_id.clone()));
            let SpellEffect::RangedSpellAttack { on_hit, .. } = &resolution.effects[0] else {
                panic!("Stupefy should retain its ranged attack wrapper");
            };
            let actual_durations = on_hit
                .iter()
                .map(|effect| match effect {
                    SpellEffect::ApplyCondition { rounds, .. } => *rounds,
                    _ => panic!("Stupefy on-hit effect should apply a condition"),
                })
                .collect::<Vec<_>>();
            assert_eq!(actual_durations, expected_durations);

            let mut replayed = state.clone();
            magic
                .apply_events(&mut replayed, &events, &spells)
                .expect("generated Extended Spell events should replay");
            let mut forged = events.clone();
            if let Some(MagicEvent::SpellCastResolved { resolution }) = forged
                .iter_mut()
                .find(|event| matches!(event, MagicEvent::SpellCastResolved { .. }))
                && let SpellEffect::RangedSpellAttack { on_hit, .. } = &mut resolution.effects[0]
                && let SpellEffect::ApplyCondition { rounds, .. } = &mut on_hit[0]
            {
                *rounds += 1;
            }
            assert_eq!(
                magic.apply_events(&mut replayed, &forged, &spells),
                Err(MagicError::InvalidEventSequence)
            );
            state = replayed;
        }
    }

    #[test]
    fn extended_spell_caps_at_twenty_four_hours_and_rejects_short_effects() {
        let spell_id = id("test.spell.long-condition");
        let extended_id = id("ww.metamagic.extended-spell");
        let mut long_spell = spell("test.spell.long-condition", 1);
        long_spell.effects = vec![SpellEffect::ApplyCondition {
            ends_on_save: None,
            condition: id("test.condition.long"),
            rounds: 10_000,
        }];
        let mut short_spell = spell("test.spell.short-condition", 1);
        short_spell.effects = vec![SpellEffect::ApplyCondition {
            ends_on_save: None,
            condition: id("test.condition.short"),
            rounds: 9,
        }];
        let spells = [long_spell, short_spell];
        let mut magic = rules(SpellPreparation::KnownSpells);
        magic.known_metamagic.insert(extended_id.clone());
        magic.sorcery_point_resource = Some(id("ww.resource.sorcery-points"));
        magic.metamagic_options.insert(
            extended_id.clone(),
            MetamagicOptionRules {
                cost: MetamagicPointCost::Fixed(1),
                compatible_with: Vec::new(),
                transformations: vec![MetamagicTransformation::DoubleConditionDuration {
                    minimum_rounds: 10,
                    maximum_rounds: 14_400,
                }],
            },
        );
        let state = CharacterSpellcasting {
            known_spells: vec![spell_id.clone(), id("test.spell.short-condition")],
            slots: [(1, 1)]
                .into_iter()
                .map(|(level, uses)| {
                    (
                        level,
                        CharacterResource {
                            current: uses,
                            maximum: uses,
                        },
                    )
                })
                .collect(),
            ..CharacterSpellcasting::default()
        };
        let long_events = magic.handle(
            &state,
            &MagicCommand::CastSpellWithMetamagic {
                spell: spell_id,
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![extended_id.clone()],
            },
            &spells,
        );
        assert!(matches!(
            long_events.first(),
            Some(MagicEvent::SpellSlotSpent { .. })
        ));
        let long_resolution = long_events.iter().find_map(|event| match event {
            MagicEvent::SpellCastResolved { resolution } => Some(resolution),
            _ => None,
        });
        assert_eq!(
            long_resolution
                .expect("long condition spell should resolve")
                .effects,
            [SpellEffect::ApplyCondition {
                ends_on_save: None,
                condition: id("test.condition.long"),
                rounds: 14_400,
            }]
        );

        let short_events = magic.handle(
            &state,
            &MagicCommand::CastSpellWithMetamagic {
                spell: id("test.spell.short-condition"),
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![extended_id],
            },
            &spells,
        );
        assert!(matches!(
            short_events.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason.contains("cannot apply to this spell's typed effects")
        ));
        assert_eq!(state.slots[&1].current, 1);
    }

    fn rules(preparation: SpellPreparation) -> MagicRules {
        MagicRules::new(9, preparation).expect("test profile is valid")
    }

    fn class_profile_with_progression(class: ContentId, spell: ContentId) -> ClassMagicProfile {
        ClassMagicProfile {
            class_id: class.clone(),
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            allow_cantrip_replacements: false,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            spell_grants: vec![SpellGrant {
                source: class,
                spells: vec![spell],
            }],
            class_progression: vec![
                ClassMagicProgression {
                    class_level: 1,
                    proficiency_bonus: 2,
                    cantrips_known: 4,
                    spells_known: 3,
                    slot_maxima: [2, 0, 0, 0, 0, 0, 0, 0, 0],
                    sorcery_points: 0,
                    metamagic_options: 0,
                    spell_replacements_on_level_up: 0,
                    feature_choices: Vec::new(),
                },
                ClassMagicProgression {
                    class_level: 2,
                    proficiency_bonus: 2,
                    cantrips_known: 4,
                    spells_known: 4,
                    slot_maxima: [3, 0, 0, 0, 0, 0, 0, 0, 0],
                    sorcery_points: 2,
                    metamagic_options: 0,
                    spell_replacements_on_level_up: 2,
                    feature_choices: Vec::new(),
                },
            ],
            slot_progression: Vec::new(),
        }
    }

    #[test]
    fn class_magic_profile_supplies_policy_grants_and_slot_progression() {
        let class = id("class.willpower");
        let spell_id = id("spell.lumos");
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fixture".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 1,
            hit_die: 10,
        });
        let catalog = RulesetCatalog {
            magic_profiles: vec![class_profile_with_progression(
                class.clone(),
                spell_id.clone(),
            )],
            ..RulesetCatalog::default()
        };
        let mut rules = catalog
            .magic_rules_for_character(&character)
            .expect("one casting class should resolve")
            .expect("the class has a magic profile");
        let spells = vec![spell("spell.lumos", 0)];
        let empty = CharacterSpellcasting::default();

        let closed = rules.handle(
            &empty,
            &MagicCommand::LearnSpell {
                spell: spell_id.clone(),
                source: class.clone(),
            },
            &spells,
        );
        assert!(matches!(
            closed.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason == &MagicError::LearningWindowClosed.to_string()
        ));

        rules.set_learning_window_open(true);
        assert!(matches!(
            rules
                .handle(
                    &empty,
                    &MagicCommand::LearnSpell {
                        spell: spell_id.clone(),
                        source: class,
                    },
                    &spells,
                )
                .as_slice(),
            [MagicEvent::SpellLearned { .. }]
        ));
        assert!(matches!(
            rules.handle(
                &empty,
                &MagicCommand::RecalculateSlots { character_level: 1 },
                &spells,
            )
            .as_slice(),
            [MagicEvent::SpellSlotsRecalculated { current, .. }]
                if current.get(&1).is_some_and(|slot| slot.maximum == 2 && slot.current == 2)
        ));

        rules.set_preparation_window_open(true);
        assert!(matches!(
            rules.handle(
                &empty,
                &MagicCommand::PrepareSpells {
                    spells: vec![spell_id],
                },
                &spells,
            )
            .as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason == &MagicError::PreparationNotSupported.to_string()
        ));

        character.classes.push(ClassLevel {
            class_id: id("class.nonmagical"),
            level: 1,
            hit_die: 8,
        });
        assert_eq!(
            catalog.magic_rules_for_character(&character),
            Err(MagicError::MultipleCastingClassesUnsupported)
        );
    }

    #[test]
    fn learning_requires_a_granting_source_and_emits_an_event() {
        let source = id("class.willpower");
        let lumos = spell("spell.lumos", 0);
        let spells = vec![lumos.clone()];
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.grant_spells(source.clone(), [lumos.id.clone()]);
        let state = CharacterSpellcasting::default();

        let closed = rules.handle(
            &state,
            &MagicCommand::LearnSpell {
                spell: lumos.id.clone(),
                source: source.clone(),
            },
            &spells,
        );
        assert!(
            matches!(closed.as_slice(), [MagicEvent::MagicCommandRejected { reason }]
            if reason == &MagicError::LearningWindowClosed.to_string())
        );
        rules.set_learning_window_open(true);

        let events = rules.handle(
            &state,
            &MagicCommand::LearnSpell {
                spell: lumos.id.clone(),
                source: source.clone(),
            },
            &spells,
        );

        assert_eq!(
            events,
            vec![MagicEvent::SpellLearned {
                spell: lumos.id.clone(),
                source,
                bonus: false,
            }]
        );
        let mut learned = state;
        apply_magic_events(&mut learned, &events);
        assert_eq!(learned.known_spells, vec![lumos.id]);
    }

    #[test]
    fn replacement_is_limited_to_authorized_level_windows() {
        let source = id("class.willpower");
        let previous = id("spell.expelliarmus");
        let replacement = spell("spell.protego", 1);
        let spells = vec![spell("spell.expelliarmus", 1), replacement.clone()];
        let mut state = CharacterSpellcasting {
            known_spells: vec![previous.clone()],
            prepared_spells: vec![previous.clone()],
            ..CharacterSpellcasting::default()
        };
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.grant_spells(source.clone(), [replacement.id.clone()]);
        rules.set_learning_window_open(true);

        let events = rules.handle(
            &state,
            &MagicCommand::ReplaceSpell {
                previous,
                replacement: replacement.id.clone(),
                source,
            },
            &spells,
        );

        assert!(matches!(
            events.as_slice(),
            [MagicEvent::SpellReplaced { .. }]
        ));
        apply_magic_events(&mut state, &events);
        assert_eq!(state.known_spells, vec![replacement.id]);
        assert_eq!(state.prepared_spells, Vec::<ContentId>::new());
    }

    #[test]
    fn bonus_spell_learning_is_tracked_and_replacements_are_rejected_without_mutation() {
        let source = id("feature.school.secret-keeper");
        let bonus = spell("spell.fidelius", 9);
        let replacement = spell("spell.other", 9);
        let spells = vec![bonus.clone(), replacement.clone()];
        let mut state = CharacterSpellcasting::default();
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.grant_bonus_spells(source.clone(), [bonus.id.clone()]);
        rules.grant_spells(source.clone(), [replacement.id.clone()]);
        rules.set_learning_window_open(true);

        let learned = rules.handle(
            &state,
            &MagicCommand::LearnSpell {
                spell: bonus.id.clone(),
                source: source.clone(),
            },
            &spells,
        );
        assert!(matches!(
            learned.as_slice(),
            [MagicEvent::SpellLearned { spell, bonus: true, .. }] if spell == &bonus.id
        ));
        rules
            .apply_events(&mut state, &learned, &spells)
            .expect("bonus spell event should replay");
        assert_eq!(
            state.known_spells.as_slice(),
            std::slice::from_ref(&bonus.id)
        );
        assert_eq!(
            state.bonus_spells.as_slice(),
            std::slice::from_ref(&bonus.id)
        );

        let expected_rejection_error = MagicError::BonusSpellCannotBeReplaced(bonus.id.clone());
        let expected_rejection = expected_rejection_error.to_string();

        let rejected = rules.handle(
            &state,
            &MagicCommand::ReplaceSpell {
                previous: bonus.id,
                replacement: replacement.id,
                source,
            },
            &spells,
        );
        assert!(matches!(
            rejected.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason == &expected_rejection
        ));
        let before_replay = state.clone();
        rules
            .apply_events(&mut state, &rejected, &spells)
            .expect("rejected command events remain replay-safe");
        assert_eq!(state, before_replay);
    }

    #[test]
    fn preparation_is_atomic_and_accepts_only_known_leveled_spells() {
        let mut state = CharacterSpellcasting {
            known_spells: vec![id("spell.protego"), id("spell.lumos")],
            ..CharacterSpellcasting::default()
        };
        let spells = vec![spell("spell.lumos", 0), spell("spell.protego", 1)];
        let mut rules = rules(SpellPreparation::Prepared { capacity: 1 });
        rules.set_preparation_window_open(true);

        let accepted = rules.handle(
            &state,
            &MagicCommand::PrepareSpells {
                spells: vec![id("spell.protego")],
            },
            &spells,
        );
        assert!(matches!(
            accepted.as_slice(),
            [MagicEvent::PreparedSpellsChanged { .. }]
        ));
        apply_magic_events(&mut state, &accepted);
        assert_eq!(state.prepared_spells, vec![id("spell.protego")]);

        let rejected = rules.handle(
            &state,
            &MagicCommand::PrepareSpells {
                spells: vec![id("spell.protego"), id("spell.unknown")],
            },
            &spells,
        );
        assert!(matches!(
            rejected.as_slice(),
            [MagicEvent::MagicCommandRejected { .. }]
        ));
        assert_eq!(state.prepared_spells, vec![id("spell.protego")]);

        let cantrip = rules.handle(
            &state,
            &MagicCommand::PrepareSpells {
                spells: vec![id("spell.lumos")],
            },
            &spells,
        );
        assert!(matches!(
            cantrip.as_slice(),
            [MagicEvent::MagicCommandRejected { .. }]
        ));
        assert_eq!(state.prepared_spells, vec![id("spell.protego")]);
    }

    #[test]
    fn spells_known_profile_rejects_preparation_but_allows_known_casts() {
        let source = id("class.willpower");
        let protego = spell("spell.protego", 1);
        let spells = vec![protego.clone()];
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.grant_spells(source, [protego.id.clone()]);
        let mut state = CharacterSpellcasting {
            known_spells: vec![protego.id.clone()],
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };
        rules.set_preparation_window_open(true);

        let preparation = rules.handle(
            &state,
            &MagicCommand::PrepareSpells {
                spells: vec![protego.id.clone()],
            },
            &spells,
        );
        assert!(
            matches!(preparation.as_slice(), [MagicEvent::MagicCommandRejected { reason }] if
            reason == &MagicError::PreparationNotSupported.to_string())
        );

        let cast = rules.handle(
            &state,
            &MagicCommand::CastSpell {
                spell: protego.id,
                slot_level: Some(1),
                character_level: 1,
            },
            &spells,
        );
        assert!(matches!(
            cast.as_slice(),
            [
                MagicEvent::SpellSlotSpent {
                    level: 1,
                    previous: 1,
                    current: 0
                },
                MagicEvent::SpellCastResolved { .. }
            ]
        ));
        apply_magic_events(&mut state, &cast);
        assert_eq!(state.slots[&1].current, 0);
    }

    #[test]
    fn slot_progression_adds_capacity_without_refilling_spent_slots() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules
            .set_slot_progression(1, [2, 0, 0, 0, 0, 0, 0, 0, 0])
            .unwrap();
        rules
            .set_slot_progression(2, [3, 0, 0, 0, 0, 0, 0, 0, 0])
            .unwrap();
        let mut state = CharacterSpellcasting {
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 2,
                },
            )]),
            ..CharacterSpellcasting::default()
        };

        let events = rules.handle(
            &state,
            &MagicCommand::RecalculateSlots { character_level: 2 },
            &[],
        );
        apply_magic_events(&mut state, &events);

        assert_eq!(
            state.slots[&1],
            CharacterResource {
                current: 2,
                maximum: 3,
            }
        );
    }

    #[test]
    fn leveled_cast_applies_each_upcast_threshold_and_spends_one_slot() {
        let mut stupefy = spell("spell.stupefy", 1);
        stupefy.effects.push(SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup { count: 2, sides: 6 }],
            damage_type: id("damage.force"),
        });
        stupefy.upcast = vec![
            SpellUpcastStep {
                slot_level: 2,
                additional_effects: vec![SpellEffect::Damage {
                    double_damage_to_magic_resistance: false,
                    dice: vec![DiceGroup { count: 1, sides: 6 }],
                    damage_type: id("damage.force"),
                }],
            },
            SpellUpcastStep {
                slot_level: 3,
                additional_effects: vec![SpellEffect::ApplyCondition {
                    ends_on_save: None,
                    condition: id("condition.stunned"),
                    rounds: 1,
                }],
            },
        ];
        let state = CharacterSpellcasting {
            known_spells: vec![stupefy.id.clone()],
            slots: BTreeMap::from([(
                3,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };
        let rules = rules(SpellPreparation::KnownSpells);

        let events = rules.handle(
            &state,
            &MagicCommand::CastSpell {
                spell: stupefy.id.clone(),
                slot_level: Some(3),
                character_level: 1,
            },
            &[stupefy.clone()],
        );

        assert!(matches!(events.as_slice(), [
            MagicEvent::SpellSlotSpent { level: 3, previous: 1, current: 0 },
            MagicEvent::SpellCastResolved { resolution }
        ] if resolution.effects.len() == 3));
    }

    #[test]
    fn saving_throw_upcast_adds_effects_to_both_save_branches() {
        let damage = SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup { count: 5, sides: 8 }],
            damage_type: id("damage.bludgeoning"),
        };
        let mut deprimo = spell("spell.deprimo", 3);
        deprimo.effects = vec![SpellEffect::SavingThrow {
            ability: id("ability.strength"),
            on_success: vec![damage.clone()],
            on_failure: vec![damage],
            half_damage_on_success: true,
            upcast: vec![
                SpellUpcastStep {
                    slot_level: 4,
                    additional_effects: vec![SpellEffect::Damage {
                        double_damage_to_magic_resistance: false,
                        dice: vec![DiceGroup { count: 1, sides: 8 }],
                        damage_type: id("damage.bludgeoning"),
                    }],
                },
                SpellUpcastStep {
                    slot_level: 5,
                    additional_effects: vec![SpellEffect::Damage {
                        double_damage_to_magic_resistance: false,
                        dice: vec![DiceGroup { count: 1, sides: 8 }],
                        damage_type: id("damage.bludgeoning"),
                    }],
                },
            ],
        }];
        let state = CharacterSpellcasting {
            known_spells: vec![deprimo.id.clone()],
            slots: BTreeMap::from([(
                5,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };

        let events = rules(SpellPreparation::KnownSpells).handle(
            &state,
            &MagicCommand::CastSpell {
                spell: deprimo.id.clone(),
                slot_level: Some(5),
                character_level: 5,
            },
            &[deprimo],
        );

        assert!(matches!(events.as_slice(), [
            MagicEvent::SpellSlotSpent { level: 5, previous: 1, current: 0 },
            MagicEvent::SpellCastResolved { resolution }
        ] if matches!(resolution.effects.as_slice(), [
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                half_damage_on_success: true,
                upcast,
                ..
            }
        ] if upcast.is_empty()
            && matches!(on_success.as_slice(), [SpellEffect::Damage { dice, .. }] if dice == &[DiceGroup { count: 7, sides: 8 }])
            && matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, .. }] if dice == &[DiceGroup { count: 7, sides: 8 }]))));
    }

    #[test]
    fn fierce_spell_spends_points_and_applies_effects_at_the_increased_level() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.class_level = 3;
        rules.highest_available_spell_slot_level = 2;
        rules.fierce_spell = Some(FierceSpellProfile {
            minimum_class_level: 3,
            maximum_level_increase: 2,
            sorcery_points_per_level: 2,
        });
        rules.sorcery_point_resource = Some(id("resource.sorcery-points"));

        let mut spell = spell("spell.upcast", 1);
        spell.upcast.push(SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::SceneFlag {
                key: "fierce.upcast".to_owned(),
                value: 1,
                add: false,
            }],
        });
        let state = CharacterSpellcasting {
            known_spells: vec![spell.id.clone()],
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };

        let events = rules.handle(
            &state,
            &MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 3,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 1,
            },
            &[spell.clone()],
        );

        assert!(matches!(events.as_slice(), [
            MagicEvent::SpellSlotSpent { level: 1, previous: 1, current: 0 },
            MagicEvent::SpellCastResolved { resolution }
        ] if resolution.slot_level == Some(1)
            && resolution.effective_spell_level() == 2
            && resolution.fierce_spell_level_increase == 1
            && resolution.sorcery_points_spent == 2
            && resolution.sorcery_point_resource.as_ref() == Some(&id("resource.sorcery-points"))
            && resolution.effects.len() == 1));

        let over_limit = rules.handle(
            &state,
            &MagicCommand::CastSpellWithAdjustments {
                spell: id("spell.upcast"),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 3,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 2,
            },
            &[spell],
        );
        assert!(matches!(
            over_limit.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason.contains("above the highest available slot level 2")
        ));
    }

    #[test]
    fn fierce_spell_is_unavailable_before_its_profiled_class_level() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.class_level = 2;
        rules.fierce_spell = Some(FierceSpellProfile {
            minimum_class_level: 3,
            maximum_level_increase: 2,
            sorcery_points_per_level: 2,
        });
        rules.sorcery_point_resource = Some(id("resource.sorcery-points"));
        let spell = spell("spell.upcast", 1);
        let state = CharacterSpellcasting {
            known_spells: vec![spell.id.clone()],
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };

        let events = rules.handle(
            &state,
            &MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 2,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 1,
            },
            &[spell],
        );

        assert!(matches!(
            events.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason == &MagicError::FierceSpellUnavailable.to_string()
        ));
    }

    #[test]
    fn old_spell_cast_resolution_defaults_to_no_fierce_spell_increase() {
        let old_resolution = r#"(spell: "spell.protego", slot_level: Some(1), character_level: 3, free_cast_resource: None, metamagic_options: [], sorcery_point_resource: None, sorcery_points_spent: 0, effects: [])"#;

        let resolution: super::SpellCastResolution =
            ron::from_str(old_resolution).expect("older cast events should remain readable");

        assert_eq!(resolution.fierce_spell_level_increase, 0);
        assert_eq!(resolution.effective_spell_level(), 1);
    }

    #[test]
    fn old_saving_throw_application_defaults_to_not_automatically_failed() {
        let old_application = r#"SavingThrow(roll: (request: (label: "Dexterity save", dice: [(count: 1, sides: 20)], modifier: 0, mode: Normal, drop_lowest: 0, drop_highest: 0), dice: [(sides: 20, value: 12, kept: true)], total: 12), dc: 13, success: false, effects: [])"#;

        let application: super::SpellEffectApplication =
            ron::from_str(old_application).expect("older save snapshots should remain readable");

        assert!(matches!(
            application,
            super::SpellEffectApplication::SavingThrow {
                auto_failed: false,
                ..
            }
        ));
    }

    #[test]
    fn old_ranged_spell_effects_default_to_no_on_hit_cantrip_scaling() {
        let old_effect = r#"RangedSpellAttack(on_hit: [ApplyCondition(condition: "spell.stunned", rounds: 1)], on_hit_upcast: [])"#;

        let effect: SpellEffect =
            ron::from_str(old_effect).expect("older ranged spell effects should remain readable");

        assert!(matches!(
            effect,
            SpellEffect::RangedSpellAttack {
                on_hit_cantrip_scaling,
                additional_attacks_upcast,
                ..
            } if on_hit_cantrip_scaling.is_empty() && additional_attacks_upcast.is_empty()
        ));
    }

    #[test]
    fn upcast_attack_metadata_expands_to_separate_ranged_attacks() {
        let mut spell = spell("test.spell.sagittario", 1);
        spell.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::Damage {
                dice: vec![DiceGroup { count: 1, sides: 8 }],
                damage_type: id("test.damage.piercing"),
                double_damage_to_magic_resistance: false,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: (2..=9)
                .map(|slot_level| crate::SpellAttackUpcastStep {
                    slot_level,
                    additional_attacks: 1,
                })
                .collect(),
        }];
        let mut effects = spell.effects.clone();

        super::apply_slot_upcast(&spell, 3, &mut effects);

        assert_eq!(effects.len(), 3);
        assert!(effects.iter().all(|effect| matches!(
            effect,
            SpellEffect::RangedSpellAttack {
                on_hit,
                additional_attacks_upcast,
                ..
            } if matches!(on_hit.as_slice(), [SpellEffect::Damage {
                dice,
                damage_type,
                ..
            }] if dice == &[DiceGroup { count: 1, sides: 8 }]
                && damage_type.as_str() == "test.damage.piercing")
                && additional_attacks_upcast.is_empty()
        )));
    }

    #[test]
    fn old_damage_applications_default_to_a_single_damage_multiplier() {
        let current = SpellEffectApplication::Damage {
            target: crate::CombatTarget::Enemy,
            damage_type: id("test.damage.necrotic"),
            roll: DiceRoll {
                request: DiceRollRequest {
                    label: "Conjunctivia damage".to_owned(),
                    dice: vec![DiceGroup { count: 1, sides: 6 }],
                    modifier: 0,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                },
                dice: vec![RolledDie {
                    sides: 6,
                    value: 3,
                    kept: true,
                }],
                total: 3,
            },
            damage_multiplier: 2,
            half_damage: false,
            previous_hit_points: 10,
            current_hit_points: 4,
        };
        let serialized = ron::ser::to_string(&current).expect("application should serialize");
        let old = serialized.replace("damage_multiplier:2,", "");

        let restored: SpellEffectApplication =
            ron::from_str(&old).expect("older damage snapshots omit the multiplier");
        assert!(matches!(
            restored,
            SpellEffectApplication::Damage {
                damage_multiplier: 1,
                ..
            }
        ));
    }

    #[test]
    fn cantrip_scaling_uses_character_level_and_spends_no_slot() {
        let mut lumos = spell("spell.lumos", 0);
        lumos.effects.push(SpellEffect::SceneFlag {
            key: "light.radius".to_owned(),
            value: 1,
            add: false,
        });
        lumos.cantrip_scaling.push(CantripScale {
            character_level: 5,
            additional_effects: vec![SpellEffect::SceneFlag {
                key: "light.radius".to_owned(),
                value: 5,
                add: false,
            }],
        });
        let state = CharacterSpellcasting {
            known_spells: vec![lumos.id.clone()],
            ..CharacterSpellcasting::default()
        };
        let rules = rules(SpellPreparation::Prepared { capacity: 2 });

        let events = rules.handle(
            &state,
            &MagicCommand::CastSpell {
                spell: lumos.id.clone(),
                slot_level: None,
                character_level: 5,
            },
            &[lumos],
        );

        assert!(
            matches!(events.as_slice(), [MagicEvent::SpellCastResolved { resolution }]
            if resolution.slot_level.is_none() && resolution.effects.len() == 2)
        );
    }

    #[test]
    fn ranged_cantrip_damage_scales_with_character_level_inside_one_attack() {
        let mut bombarda = spell("spell.bombarda", 0);
        let damage = SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup {
                count: 1,
                sides: 10,
            }],
            damage_type: id("damage.bludgeoning"),
        };
        bombarda.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![damage.clone()],
            on_hit_cantrip_scaling: vec![
                CantripScale {
                    character_level: 5,
                    additional_effects: vec![damage.clone()],
                },
                CantripScale {
                    character_level: 11,
                    additional_effects: vec![damage.clone()],
                },
                CantripScale {
                    character_level: 17,
                    additional_effects: vec![damage],
                },
            ],
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];
        let character = CharacterSpellcasting {
            known_spells: vec![bombarda.id.clone()],
            ..CharacterSpellcasting::default()
        };
        let rules = rules(SpellPreparation::KnownSpells);

        for (character_level, expected_dice) in [(1, 1), (5, 2), (11, 3), (17, 4)] {
            let events = rules.handle(
                &character,
                &MagicCommand::CastSpell {
                    spell: bombarda.id.clone(),
                    slot_level: None,
                    character_level,
                },
                std::slice::from_ref(&bombarda),
            );
            assert!(matches!(
                events.as_slice(),
                [MagicEvent::SpellCastResolved { resolution }]
                    if resolution.slot_level.is_none()
                        && matches!(resolution.effects.as_slice(), [SpellEffect::RangedSpellAttack {
                            on_hit,
                            on_hit_cantrip_scaling,
                            ..
                        }] if on_hit.len() == expected_dice
                            && on_hit_cantrip_scaling.is_empty())
            ));
        }
    }
}
