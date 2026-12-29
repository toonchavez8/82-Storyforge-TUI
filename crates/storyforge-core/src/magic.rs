use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AtomicEffect, CharacterAggregate, CharacterResource, CharacterSpellcasting, ClassMagicProfile,
    CombatCondition, CombatTarget, ContentId, DiceRoll, FierceSpellProfile, FlexibleCastingAction,
    MetamagicOptionRules, MetamagicTransformation, PreparedSpellCapacity, ResistantSpellProfile,
    RulesetCatalog, SpellDefinition, SpellEffect, SpellTag,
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
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    always_prepared_spells: BTreeSet<ContentId>,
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
    resistant_spell: Option<ResistantSpellProfile>,
    #[serde(default)]
    class_level: u8,
    #[serde(default)]
    highest_available_spell_slot_level: u8,
    #[serde(default)]
    quickened_spell_allows_leveled_action: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    tagged_spell_level_increases: BTreeMap<SpellTag, u8>,
}

#[derive(Clone, Copy)]
struct SpellCastIntent<'a> {
    spell_id: &'a ContentId,
    slot_level: Option<u8>,
    character_level: u8,
    ritual: bool,
    free_cast_resource: Option<&'a ContentId>,
    metamagic_options: &'a [ContentId],
    fierce_spell_level_increase: u8,
    resistant_spell_level_increase: u8,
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
            always_prepared_spells: BTreeSet::new(),
            slot_progression: BTreeMap::new(),
            metamagic_options: BTreeMap::new(),
            known_metamagic: BTreeSet::new(),
            sorcery_point_resource: None,
            fierce_spell: None,
            resistant_spell: None,
            class_level: 0,
            highest_available_spell_slot_level: maximum_spell_level,
            quickened_spell_allows_leveled_action: false,
            tagged_spell_level_increases: BTreeMap::new(),
        })
    }

    /// Builds runtime spell rules from a validated class profile.
    ///
    /// Learning and preparation windows remain closed until the active game
    /// context opens them. Use `RulesetCatalog::magic_rules_for_character` to
    /// resolve character-dependent preparation capacity.
    ///
    /// # Errors
    ///
    /// Returns an error when the maximum spell level or slot progression is
    /// outside the supported range, or when capacity requires a character.
    pub fn from_class_profile(profile: &ClassMagicProfile) -> Result<Self, MagicError> {
        if profile.preparation_capacity.is_some() {
            return Err(MagicError::PreparationRequiresCharacter);
        }
        Self::from_class_profile_base(profile)
    }

    fn from_class_profile_base(profile: &ClassMagicProfile) -> Result<Self, MagicError> {
        let mut rules = Self::new(profile.maximum_spell_level, profile.preparation)?;
        for grant in &profile.spell_grants {
            rules.grant_spells(grant.source.clone(), grant.spells.iter().cloned());
        }
        rules.fierce_spell.clone_from(&profile.fierce_spell);
        rules.resistant_spell.clone_from(&profile.resistant_spell);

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

    /// Returns the maximum defensive-only level increase for a selected cast.
    #[must_use]
    pub fn maximum_resistant_spell_level_increase(
        &self,
        slot_level: Option<u8>,
        fierce_spell_level_increase: u8,
    ) -> u8 {
        if self.resistant_spell.is_none() {
            return 0;
        }
        let current_level = slot_level
            .unwrap_or(0)
            .saturating_add(fierce_spell_level_increase);
        self.highest_available_spell_slot_level
            .saturating_sub(current_level)
    }

    /// Returns the configured Resistant Spell cost per increased level.
    #[must_use]
    pub fn resistant_spell_sorcery_points_per_level(&self) -> Option<u8> {
        self.resistant_spell
            .as_ref()
            .map(|profile| profile.sorcery_points_per_level)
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
            _ => self.cast_command(state, command, spells),
        }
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
        let ordinary_count = requested
            .iter()
            .filter(|spell| !self.always_prepared_spells.contains(*spell))
            .count();
        if ordinary_count > usize::from(capacity) {
            return Err(MagicError::PreparationCapacityExceeded {
                capacity,
                requested: ordinary_count,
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
        let mut current = requested.to_vec();
        for spell in &self.always_prepared_spells {
            if state.known_spells.contains(spell) && !current.contains(spell) {
                current.push(spell.clone());
            }
        }
        Ok(vec![MagicEvent::PreparedSpellsChanged {
            previous: state.prepared_spells.clone(),
            current,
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
}

mod applications;
mod casting;
mod costs;
mod errors;
mod models;
mod profiles;
mod replay;
mod replay_commands;
mod scaling;
mod validation;

pub use applications::*;
pub use errors::MagicError;
pub use models::*;
pub use replay::apply_magic_events;
pub(crate) use scaling::spell_effects_contain_saving_throw;
pub use scaling::spell_effects_for_cast_level;

use replay_commands::command_from_magic_events;
use validation::{find_spell, recalculate_slot_resources, validate_spell_definition};

#[cfg(test)]
mod tests {
    mod acid_arrow_tests;

    use std::collections::BTreeMap;

    use super::{
        MagicCommand, MagicError, MagicEvent, MagicRules, SpellPreparation, apply_magic_events,
    };
    use crate::{
        AtomicEffect, CantripScale, CharacterAggregate, CharacterResource, CharacterSpellcasting,
        ClassLevel, ClassMagicProfile, ClassMagicProgression, ContentId, DiceGroup, DiceRoll,
        DiceRollRequest, FierceSpellProfile, MetamagicOptionRules, MetamagicPointCost,
        MetamagicTransformation, PreparedSpellCapacity, ResistantSpellProfile, RollMode, RolledDie,
        RulesetCatalog, SpellDefinition, SpellEffect, SpellEffectApplication, SpellGrant,
        SpellUpcastStep,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    #[test]
    fn old_targeted_spell_cast_event_defaults_to_no_condition_cure() {
        let cast: crate::TargetedSpellCast =
            ron::from_str("(target: Player, magic_events: [], applications: [])")
                .expect("old targeted spell cast payload should deserialize");

        assert_eq!(cast.area_center_feet_from_player, None);
        assert_eq!(cast.condition_to_remove, None);

        let area: SpellEffectApplication =
            ron::from_str("Area(center: Enemy, radius_feet: 5, targets: [])")
                .expect("old area snapshots should deserialize");
        assert!(matches!(
            area,
            SpellEffectApplication::Area {
                center_feet_from_player: None,
                ..
            }
        ));
    }

    #[test]
    fn reparifors_requires_a_cure_level_at_least_the_condition_source_level() {
        let condition = id("condition.stupefied");
        let effect: SpellEffect =
            ron::from_str("RemoveOneCondition(conditions: [\"condition.stupefied\"],)")
                .expect("old cure effect payloads should default to the source-level check");
        assert!(matches!(
            effect,
            SpellEffect::RemoveOneCondition {
                must_meet_source_spell_level: true,
                ..
            }
        ));

        let mut resolution = super::SpellCastResolution {
            spell: id("spell.reparifors"),
            slot_level: Some(1),
            character_level: 1,
            free_cast_resource: None,
            metamagic_options: Vec::new(),
            sorcery_point_resource: None,
            sorcery_points_spent: 0,
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            automatic_spell_level_increase: 0,
            heightened_first_save: false,
            quickened_spell: false,
            quickened_spell_action_cantrip_only: true,
            prior_incantato_reveal: None,
            effects: vec![effect],
        };
        let active = crate::CombatCondition {
            appearance_description: None,
            target: crate::CombatTarget::Enemy,
            condition: condition.clone(),
            source_spell: Some(id("spell.stupefy")),
            source_spell_level: Some(2),
            concentration_slot_level: None,
            rounds_remaining: 2,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        };

        assert!(!resolution.can_cure_condition(
            crate::CombatTarget::Enemy,
            &condition,
            std::slice::from_ref(&active),
        ));
        assert!(!resolution.can_cure_condition(
            crate::CombatTarget::Player,
            &condition,
            std::slice::from_ref(&active),
        ));

        resolution.slot_level = Some(2);
        assert!(resolution.can_cure_condition(
            crate::CombatTarget::Enemy,
            &condition,
            std::slice::from_ref(&active),
        ));

        resolution.slot_level = Some(1);
        let mut legacy_active = active;
        legacy_active.source_spell_level = None;
        assert!(resolution.can_cure_condition(
            crate::CombatTarget::Enemy,
            &condition,
            std::slice::from_ref(&legacy_active),
        ));
    }

    #[test]
    fn legacy_spell_cast_resolution_defaults_prior_incantato_reveal_to_none() {
        let legacy = r#"(
            spell: "test.spell.legacy",
            slot_level: None,
            character_level: 1,
            free_cast_resource: None,
            metamagic_options: [],
            sorcery_point_resource: None,
            sorcery_points_spent: 0,
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            heightened_first_save: false,
            quickened_spell: false,
            quickened_spell_action_cantrip_only: true,
            effects: [],
        )"#;

        let resolution: super::SpellCastResolution =
            ron::from_str(legacy).expect("old cast resolutions remain readable");

        assert_eq!(resolution.prior_incantato_reveal, None);
    }

    fn spell(id_value: &str, level: u8) -> SpellDefinition {
        SpellDefinition {
            id: id(id_value),
            title: id_value.to_owned(),
            level,
            school: "test".to_owned(),
            tags: Vec::new(),
            description: String::new(),
            ritual: false,
            effects: Vec::new(),
            casting: crate::SpellCasting::default(),
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        }
    }

    #[test]
    fn hostile_spell_effect_plan_uses_the_authored_cast_level() {
        let mut incoming = spell("test.spell.level-gated-save", 1);
        incoming.upcast = vec![crate::SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::SavingThrow {
                ability: id("core.ability.wisdom"),
                on_success: Vec::new(),
                on_failure: Vec::new(),
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
        }];

        let first_level = super::spell_effects_for_cast_level(&incoming, 1, 1)
            .expect("the base slot level is valid");
        let second_level = super::spell_effects_for_cast_level(&incoming, 2, 1)
            .expect("the authored upcast level is valid");
        assert!(!super::spell_effects_contain_saving_throw(&first_level));
        assert!(super::spell_effects_contain_saving_throw(&second_level));

        assert!(super::spell_effects_for_cast_level(&incoming, 0, 1).is_err());

        let mut cantrip = spell("test.spell.level-gated-cantrip", 0);
        cantrip.cantrip_scaling = vec![crate::CantripScale {
            character_level: 5,
            additional_effects: vec![SpellEffect::SavingThrow {
                ability: id("core.ability.wisdom"),
                on_success: Vec::new(),
                on_failure: Vec::new(),
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
        }];
        let unscaled_cantrip = super::spell_effects_for_cast_level(&cantrip, 0, 4)
            .expect("the caster is below the cantrip threshold");
        let scaled_cantrip = super::spell_effects_for_cast_level(&cantrip, 0, 5)
            .expect("the caster meets the cantrip threshold");
        assert!(!super::spell_effects_contain_saving_throw(
            &unscaled_cantrip
        ));
        assert!(super::spell_effects_contain_saving_throw(&scaled_cantrip));
        assert!(super::spell_effects_for_cast_level(&cantrip, 0, 0).is_err());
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
    fn heightened_spell_only_resolves_for_a_spell_that_forces_a_saving_throw() {
        let heightened_id = id("ww.metamagic.heightened-spell");
        let resource_id = id("ww.resource.sorcery-points");
        let save_spell_id = id("test.spell.saving-throw");
        let attack_spell_id = id("test.spell.attack");
        let damage = SpellEffect::Damage {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            damage_type: id("test.damage.force"),
            double_damage_to_magic_resistance: false,
        };
        let mut save_spell = spell("test.spell.saving-throw", 1);
        save_spell.effects = vec![SpellEffect::SavingThrow {
            ability: id("core.ability.dexterity"),
            on_success: vec![damage.clone()],
            on_failure: vec![damage],
            half_damage_on_success: false,
            upcast: Vec::new(),
        }];
        let attack_spell = spell("test.spell.attack", 1);
        let spells = [save_spell, attack_spell];
        let mut magic = rules(SpellPreparation::KnownSpells);
        magic.known_metamagic.insert(heightened_id.clone());
        magic.sorcery_point_resource = Some(resource_id);
        magic.metamagic_options.insert(
            heightened_id.clone(),
            MetamagicOptionRules {
                cost: MetamagicPointCost::Fixed(3),
                compatible_with: Vec::new(),
                transformations: vec![MetamagicTransformation::DisadvantageOnFirstSavingThrow],
            },
        );
        let state = CharacterSpellcasting {
            known_spells: vec![save_spell_id.clone(), attack_spell_id.clone()],
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };

        let save_events = magic.handle(
            &state,
            &MagicCommand::CastSpellWithMetamagic {
                spell: save_spell_id,
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![heightened_id.clone()],
            },
            &spells,
        );
        assert!(
            save_events.iter().any(|event| matches!(
                event,
                MagicEvent::SpellCastResolved { resolution }
                    if resolution.heightened_first_save
                        && resolution.sorcery_points_spent == 3
            )),
            "{save_events:?}"
        );

        let rejected_events = magic.handle(
            &state,
            &MagicCommand::CastSpellWithMetamagic {
                spell: attack_spell_id,
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![heightened_id],
            },
            &spells,
        );
        assert!(matches!(
            rejected_events.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason.contains("cannot apply to this spell's typed effects")
        ));
        assert_eq!(state.slots[&1].current, 1);
    }

    #[test]
    fn quickened_spell_changes_action_casts_and_rejects_other_casting_times() {
        let quickened_id = id("ww.metamagic.quickened-spell");
        let resource_id = id("ww.resource.sorcery_points");
        let action_spell_id = id("test.spell.action");
        let bonus_spell_id = id("test.spell.bonus-action");
        let action_spell = spell("test.spell.action", 1);
        let mut bonus_spell = spell("test.spell.bonus-action", 1);
        bonus_spell.effects = vec![SpellEffect::Damage {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            damage_type: id("test.damage.force"),
            double_damage_to_magic_resistance: false,
        }];
        bonus_spell.casting.time = crate::SpellCastingTime::BonusAction {
            action_cantrip_only: true,
        };
        let spells = [action_spell, bonus_spell];
        let mut magic = rules(SpellPreparation::KnownSpells);
        magic.known_metamagic.insert(quickened_id.clone());
        magic.sorcery_point_resource = Some(resource_id);
        magic.metamagic_options.insert(
            quickened_id.clone(),
            MetamagicOptionRules {
                cost: MetamagicPointCost::Fixed(2),
                compatible_with: Vec::new(),
                transformations: vec![MetamagicTransformation::QuickenedSpell],
            },
        );
        let state = CharacterSpellcasting {
            known_spells: vec![action_spell_id.clone(), bonus_spell_id.clone()],
            slots: BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            )]),
            ..CharacterSpellcasting::default()
        };
        let command = MagicCommand::CastSpellWithMetamagic {
            spell: action_spell_id,
            slot_level: Some(1),
            character_level: 1,
            metamagic_options: vec![quickened_id],
        };
        let events = magic.handle(&state, &command, &spells);
        let Some(MagicEvent::SpellCastResolved { resolution }) = events.last() else {
            panic!("Quickened Spell should resolve an action spell: {events:?}");
        };
        assert!(resolution.quickened_spell);
        assert_eq!(resolution.sorcery_points_spent, 2);

        let mut replayed = state.clone();
        magic
            .apply_events(&mut replayed, &events, &spells)
            .expect("Quickened Spell should replay exactly");
        assert_eq!(replayed.slots[&1].current, 0);

        let mut forged = events.clone();
        let Some(MagicEvent::SpellCastResolved { resolution }) = forged.last_mut() else {
            unreachable!("the resolved cast event was found above");
        };
        resolution.quickened_spell = false;
        assert_eq!(
            magic.apply_events(&mut state.clone(), &forged, &spells),
            Err(MagicError::InvalidEventSequence)
        );

        let rejected = magic.handle(
            &state,
            &MagicCommand::CastSpellWithMetamagic {
                spell: bonus_spell_id,
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![id("ww.metamagic.quickened-spell")],
            },
            &spells,
        );
        assert!(
            matches!(
                rejected.as_slice(),
                [MagicEvent::MagicCommandRejected { reason }]
                    if reason == &MagicError::QuickenedSpellRequiresActionCastingTime.to_string()
            ),
            "{rejected:?}"
        );
        assert_eq!(state.slots[&1].current, 1);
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
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: None,
                target_duration_overrides: Vec::new(),
                condition: condition_id.clone(),
                rounds: 100,
            }],
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: vec![
                SpellUpcastStep {
                    slot_level: 3,
                    additional_effects: vec![SpellEffect::ApplyCondition {
                        ends_on_save: None,
                        save_timing: crate::ConditionSaveTiming::EndOfTurn,
                        damage_at_target_turn_end: None,
                        target_duration_overrides: Vec::new(),
                        condition: condition_id.clone(),
                        rounds: 600,
                    }],
                },
                SpellUpcastStep {
                    slot_level: 4,
                    additional_effects: vec![SpellEffect::ApplyCondition {
                        ends_on_save: None,
                        save_timing: crate::ConditionSaveTiming::EndOfTurn,
                        damage_at_target_turn_end: None,
                        target_duration_overrides: Vec::new(),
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
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
            condition: id("test.condition.long"),
            rounds: 10_000,
        }];
        let mut short_spell = spell("test.spell.short-condition", 1);
        short_spell.effects = vec![SpellEffect::ApplyCondition {
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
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
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: None,
                target_duration_overrides: Vec::new(),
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
            preparation_capacity: None,
            allow_cantrip_replacements: false,
            allow_cantrip_exchange_on_long_rest: false,
            short_rest_prepared_exchange_minimum_level: None,
            short_rest_slot_recovery: None,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            resistant_spell: None,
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
                    feature_grants: Vec::new(),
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
                    feature_grants: Vec::new(),
                    feature_choices: Vec::new(),
                },
            ],
            slot_progression: Vec::new(),
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the fixture checks casting, caps, and replay together"
    )]
    fn tagged_spell_features_scale_effects_with_a_slot_cap_and_replay() {
        let class = id("class.caster");
        let feature = id("feature.defensive-arts");
        let spell_id = id("spell.defensive");
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fixture".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 2,
            hit_die: 6,
        });
        let mut profile = class_profile_with_progression(class, spell_id.clone());
        profile.class_progression[1].slot_maxima = [3, 2, 1, 0, 0, 0, 0, 0, 0];
        let catalog = RulesetCatalog {
            magic_profiles: vec![profile],
            features: vec![crate::FeatureDefinition {
                id: feature.clone(),
                title: "Defensive Arts".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::IncreaseTaggedSpellLevel {
                    tag: crate::SpellTag::Defensive,
                    levels: 2,
                }],
            }],
            ..RulesetCatalog::default()
        };
        let untrained = catalog
            .magic_rules_for_character(&character)
            .unwrap()
            .unwrap();
        assert!(untrained.tagged_spell_level_increases.is_empty());
        character.features.insert(feature);
        let rules = catalog
            .magic_rules_for_character(&character)
            .unwrap()
            .unwrap();
        assert_eq!(rules.highest_available_spell_slot_level, 3);

        let mut spell = spell("spell.defensive", 1);
        spell.tags.push(crate::SpellTag::Defensive);
        spell.ritual = true;
        spell.upcast.push(SpellUpcastStep {
            slot_level: 3,
            additional_effects: vec![SpellEffect::SceneFlag {
                key: "defensive.upcast".to_owned(),
                value: 1,
                add: false,
            }],
        });
        let state = CharacterSpellcasting {
            known_spells: vec![spell_id.clone()],
            slots: (1..=3)
                .map(|level| {
                    (
                        level,
                        CharacterResource {
                            current: 1,
                            maximum: 1,
                        },
                    )
                })
                .collect(),
            ..CharacterSpellcasting::default()
        };
        for (slot, increase, effective) in [(1, 2, 3), (2, 1, 3), (3, 0, 3)] {
            let command = MagicCommand::CastSpell {
                spell: spell_id.clone(),
                slot_level: Some(slot),
                character_level: 2,
            };
            let events = rules.handle(&state, &command, std::slice::from_ref(&spell));
            let [
                MagicEvent::SpellSlotSpent { level, .. },
                MagicEvent::SpellCastResolved { resolution },
            ] = events.as_slice()
            else {
                panic!("expected a successful cast: {events:?}");
            };
            assert_eq!(*level, slot);
            assert_eq!(resolution.automatic_spell_level_increase, increase);
            assert_eq!(resolution.effective_spell_level(), effective);
            assert_eq!(resolution.effects.len(), 1);
            let mut replay = state.clone();
            rules
                .apply_events(&mut replay, &events, std::slice::from_ref(&spell))
                .unwrap();
            assert_eq!(replay.slots[&slot].current, 0);
            let mut forged = events.clone();
            let Some(MagicEvent::SpellCastResolved { resolution }) = forged.last_mut() else {
                unreachable!()
            };
            resolution.automatic_spell_level_increase = 9;
            assert!(
                rules
                    .apply_events(&mut state.clone(), &forged, std::slice::from_ref(&spell))
                    .is_err()
            );
        }
        for command in [
            MagicCommand::CastRitual {
                spell: spell_id.clone(),
                character_level: 2,
            },
            MagicCommand::CastFreeSpell {
                spell: spell_id.clone(),
                resource: id("resource.free"),
                cast_level: 1,
                character_level: 2,
            },
        ] {
            let events = rules.handle(&state, &command, std::slice::from_ref(&spell));
            let Some(MagicEvent::SpellCastResolved { resolution }) = events.last() else {
                panic!("expected a cast without a consumed slot: {events:?}");
            };
            assert_eq!(resolution.automatic_spell_level_increase, 0);
            assert_eq!(resolution.effective_spell_level(), 1);
        }
        spell.tags = vec![crate::SpellTag::Dark];
        let events = rules.handle(
            &state,
            &MagicCommand::CastSpell {
                spell: spell_id,
                slot_level: Some(1),
                character_level: 2,
            },
            std::slice::from_ref(&spell),
        );
        let Some(MagicEvent::SpellCastResolved { resolution }) = events.last() else {
            panic!("{events:?}")
        };
        assert_eq!(resolution.effective_spell_level(), 1);
        spell.tags = vec![crate::SpellTag::Defensive, crate::SpellTag::Defensive];
        assert!(!spell.has_valid_effects());
    }

    #[test]
    fn tagged_cantrips_only_increase_when_a_slot_is_consumed() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.highest_available_spell_slot_level = 3;
        rules
            .tagged_spell_level_increases
            .insert(crate::SpellTag::Dark, 1);
        let mut cantrip = spell("spell.dark-cantrip", 0);
        cantrip.tags.push(crate::SpellTag::Dark);
        cantrip.casting.cantrip_slot_upcast = true;
        cantrip.casting.targets = crate::SpellTargets::SelfOnly;
        let state = CharacterSpellcasting {
            known_spells: vec![cantrip.id.clone()],
            slots: (1..=3)
                .map(|level| {
                    (
                        level,
                        CharacterResource {
                            current: 1,
                            maximum: 1,
                        },
                    )
                })
                .collect(),
            ..CharacterSpellcasting::default()
        };
        for (slot, expected) in [(None, 0), (Some(1), 2), (Some(3), 3)] {
            let events = rules.handle(
                &state,
                &MagicCommand::CastSpell {
                    spell: cantrip.id.clone(),
                    slot_level: slot,
                    character_level: 2,
                },
                std::slice::from_ref(&cantrip),
            );
            let Some(MagicEvent::SpellCastResolved { resolution }) = events.last() else {
                panic!("expected a cantrip cast: {events:?}");
            };
            assert_eq!(resolution.effective_spell_level(), expected);
        }
    }

    #[test]
    fn feature_granted_quickened_spell_allows_a_leveled_action_spell() {
        let class = id("ww.casting.intellect");
        let spell_id = id("test.spell.action");
        let category = id("ww.category.metamagic");
        let quickened = id("ww.metamagic.quickened-spell");
        let feature_id = id("ww.feature.school.charms.lightning-fast-wand");
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fixture".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 1,
            hit_die: 6,
        });
        character.features.insert(feature_id.clone());

        let mut profile = class_profile_with_progression(class, spell_id.clone());
        profile.metamagic_category = Some(category.clone());
        let catalog = RulesetCatalog {
            magic_profiles: vec![profile],
            options: vec![crate::CharacterOptionDefinition {
                id: quickened.clone(),
                category,
                title: "Quickened Spell".to_owned(),
                description: "Cast an action spell as a bonus action.".to_owned(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: Vec::new(),
                features: Vec::new(),
                values: BTreeMap::new(),
                metamagic: Some(MetamagicOptionRules {
                    cost: MetamagicPointCost::Fixed(2),
                    compatible_with: Vec::new(),
                    transformations: vec![MetamagicTransformation::QuickenedSpell],
                }),
            }],
            features: vec![crate::FeatureDefinition {
                id: feature_id,
                title: "Lightning-Fast Wand".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![
                    AtomicEffect::GrantMetamagicOption(quickened.clone()),
                    AtomicEffect::AllowLeveledActionSpellAfterQuickened,
                ],
            }],
            ..RulesetCatalog::default()
        };
        let mut rules = catalog
            .magic_rules_for_character(&character)
            .expect("the W&W casting profile should resolve")
            .expect("the character should have a casting profile");
        assert!(rules.known_metamagic.contains(&quickened));
        assert!(rules.quickened_spell_allows_leveled_action);
        rules.sorcery_point_resource = Some(id("ww.resource.sorcery_points"));

        let events = rules.handle(
            &CharacterSpellcasting {
                known_spells: vec![spell_id.clone()],
                slots: BTreeMap::from([(
                    1,
                    CharacterResource {
                        current: 1,
                        maximum: 1,
                    },
                )]),
                ..CharacterSpellcasting::default()
            },
            &MagicCommand::CastSpellWithMetamagic {
                spell: spell_id,
                slot_level: Some(1),
                character_level: 1,
                metamagic_options: vec![quickened],
            },
            &[spell("test.spell.action", 1)],
        );
        let Some(MagicEvent::SpellCastResolved { resolution }) = events.last() else {
            panic!("feature-granted Quickened Spell should resolve: {events:?}");
        };
        assert!(resolution.quickened_spell);
        assert!(!resolution.quickened_spell_action_cantrip_only);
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
    }

    #[test]
    fn magic_uses_the_single_casting_class_in_a_permitted_multiclass_character() {
        let class = id("class.willpower");
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fixture".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 1,
            hit_die: 10,
        });
        let mut catalog = RulesetCatalog {
            magic_profiles: vec![class_profile_with_progression(class, id("spell.lumos"))],
            ..RulesetCatalog::default()
        };
        character.classes.push(ClassLevel {
            class_id: id("class.nonmagical"),
            level: 1,
            hit_die: 8,
        });
        assert_eq!(
            catalog.magic_rules_for_character(&character),
            Err(MagicError::MulticlassNotAllowed)
        );
        catalog.runtime_capabilities = Some(crate::RulesetCapabilities {
            multiclass: true,
            maximum_level: 20,
            maximum_spell_level: 9,
            attunement_limit: None,
        });
        let mut noncasting = catalog.magic_profiles[0].clone();
        noncasting.class_id = id("class.nonmagical");
        noncasting.maximum_spell_level = 0;
        noncasting.spell_grants.clear();
        for row in &mut noncasting.class_progression {
            row.cantrips_known = 0;
            row.spells_known = 0;
            row.slot_maxima = [0; 9];
        }
        catalog.magic_profiles.push(noncasting);
        let original = catalog.magic_rules_for_character(&character).unwrap();
        character.classes.swap(0, 1);
        assert_eq!(catalog.magic_rules_for_character(&character), Ok(original));

        let mut combined = catalog.clone();
        let mut second_profile = combined.magic_profiles[0].clone();
        second_profile.class_id = id("class.nonmagical");
        combined.magic_profiles[1] = second_profile;
        assert_eq!(
            combined.magic_rules_for_character(&character),
            Err(MagicError::MultipleCastingClassesUnsupported)
        );
    }

    #[test]
    fn preparation_capacity_resolves_for_the_current_character_and_class_level() {
        let class = id("class.wizard");
        let ability = id("ability.intelligence");
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fixture".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 2,
            hit_die: 6,
        });
        character.abilities.insert(ability.clone(), 15);
        let mut profile = class_profile_with_progression(class, id("spell.test"));
        profile.preparation = SpellPreparation::Prepared { capacity: 1 };
        profile.preparation_capacity =
            Some(PreparedSpellCapacity::Formula(crate::RuleFormula::Maximum(
                Box::new(crate::RuleFormula::Constant(1)),
                Box::new(crate::RuleFormula::Add(vec![
                    crate::RuleFormula::AbilityModifier(ability.clone()),
                    crate::RuleFormula::ClassLevel(id("class.wizard")),
                ])),
            )));
        assert_eq!(
            MagicRules::from_class_profile(&profile),
            Err(MagicError::PreparationRequiresCharacter)
        );
        let mut catalog = RulesetCatalog {
            magic_profiles: vec![profile],
            ..RulesetCatalog::default()
        };
        let policy = |catalog: &RulesetCatalog, character: &CharacterAggregate| {
            catalog
                .magic_rules_for_character(character)
                .unwrap()
                .unwrap()
                .preparation_policy()
        };
        assert_eq!(
            policy(&catalog, &character),
            SpellPreparation::Prepared { capacity: 4 }
        );
        character.abilities.insert(ability, 7);
        assert_eq!(
            policy(&catalog, &character),
            SpellPreparation::Prepared { capacity: 1 }
        );
        catalog.magic_profiles[0].preparation_capacity =
            Some(PreparedSpellCapacity::ClassLevelTable(vec![4, 6, 7]));
        assert_eq!(
            policy(&catalog, &character),
            SpellPreparation::Prepared { capacity: 6 }
        );
        character.classes[0].level = 4;
        assert_eq!(
            catalog.magic_rules_for_character(&character),
            Err(MagicError::MissingPreparationProgression(4))
        );
        catalog.magic_profiles[0].preparation = SpellPreparation::KnownSpells;
        assert_eq!(
            catalog.magic_rules_for_character(&character),
            Err(MagicError::InvalidPreparationCapacity)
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
                    save_timing: crate::ConditionSaveTiming::EndOfTurn,
                    damage_at_target_turn_end: None,
                    target_duration_overrides: Vec::new(),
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

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks nested upcasting and preserves delayed damage"
    )]
    #[test]
    fn ranged_attack_upcast_reaches_its_nested_save_without_scaling_delayed_damage() {
        let damage = SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup {
                count: 10,
                sides: 6,
            }],
            damage_type: id("damage.slashing"),
        };
        let wound = SpellEffect::ApplyCondition {
            condition: id("condition.sectumsempra"),
            rounds: 1,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: Some(crate::SpellDelayedDamage {
                dice: vec![DiceGroup { count: 5, sides: 6 }],
                extra_die_per_slot: None,
                damage_type: id("damage.slashing"),
            }),
            target_duration_overrides: Vec::new(),
        };
        let mut sectumsempra = spell("spell.sectumsempra", 4);
        sectumsempra.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::SavingThrow {
                ability: id("ability.constitution"),
                on_success: vec![damage.clone(), wound.clone()],
                on_failure: vec![damage, wound],
                half_damage_on_success: true,
                upcast: (5..=9)
                    .map(|slot_level| SpellUpcastStep {
                        slot_level,
                        additional_effects: vec![SpellEffect::Damage {
                            double_damage_to_magic_resistance: false,
                            dice: vec![DiceGroup { count: 2, sides: 6 }],
                            damage_type: id("damage.slashing"),
                        }],
                    })
                    .collect(),
            }],
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];
        let state = CharacterSpellcasting {
            known_spells: vec![sectumsempra.id.clone()],
            slots: BTreeMap::from([(
                7,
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
                spell: sectumsempra.id.clone(),
                slot_level: Some(7),
                character_level: 7,
            },
            &[sectumsempra],
        );

        let [
            MagicEvent::SpellSlotSpent { level: 7, .. },
            MagicEvent::SpellCastResolved { resolution },
        ] = events.as_slice()
        else {
            panic!("the upcast should spend one slot and record its effects")
        };
        let [
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_upcast,
                ..
            },
        ] = resolution.effects.as_slice()
        else {
            panic!("Sectumsempra should retain its ranged attack")
        };
        assert!(on_hit_upcast.is_empty());
        let [
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            },
        ] = on_hit.as_slice()
        else {
            panic!("the hit should retain its Constitution save")
        };
        assert!(upcast.is_empty());
        for branch in [on_success, on_failure] {
            let [
                SpellEffect::Damage { dice, .. },
                SpellEffect::ApplyCondition {
                    damage_at_target_turn_end: Some(delayed),
                    ..
                },
            ] = branch.as_slice()
            else {
                panic!("each branch should preserve immediate and delayed damage")
            };
            assert_eq!(
                dice,
                &[DiceGroup {
                    count: 16,
                    sides: 6
                }]
            );
            assert_eq!(delayed.dice, [DiceGroup { count: 5, sides: 6 }]);
        }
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
                resistant_spell_level_increase: 0,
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
                resistant_spell_level_increase: 0,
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
                resistant_spell_level_increase: 0,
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
    fn resistant_spell_only_increases_the_recorded_defensive_level() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.class_level = 3;
        rules.highest_available_spell_slot_level = 2;
        rules.resistant_spell = Some(ResistantSpellProfile {
            minimum_class_level: 3,
            sorcery_points_per_level: 1,
        });
        rules.sorcery_point_resource = Some(id("resource.sorcery-points"));

        let mut spell = spell("spell.resistant", 1);
        spell.effects.push(SpellEffect::SceneFlag {
            key: "base.effect".to_owned(),
            value: 1,
            add: false,
        });
        spell.upcast.push(SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::SceneFlag {
                key: "upcast.effect".to_owned(),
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
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 1,
            },
            &[spell.clone()],
        );

        assert!(matches!(events.as_slice(), [
            MagicEvent::SpellSlotSpent { level: 1, previous: 1, current: 0 },
            MagicEvent::SpellCastResolved { resolution }
        ] if resolution.effective_spell_level() == 1
            && resolution.resistant_spell_level() == 2
            && resolution.resistant_spell_level_increase == 1
            && resolution.sorcery_points_spent == 1
            && resolution.sorcery_point_resource.as_ref() == Some(&id("resource.sorcery-points"))
            && resolution.effects == [SpellEffect::SceneFlag {
                key: "base.effect".to_owned(),
                value: 1,
                add: false,
            }]));

        let over_limit = rules.handle(
            &state,
            &MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 3,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 2,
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
    fn resistant_spell_is_unavailable_before_its_profiled_class_level() {
        let mut rules = rules(SpellPreparation::KnownSpells);
        rules.class_level = 2;
        rules.resistant_spell = Some(ResistantSpellProfile {
            minimum_class_level: 3,
            sorcery_points_per_level: 1,
        });
        rules.sorcery_point_resource = Some(id("resource.sorcery-points"));
        let spell = spell("spell.resistant", 1);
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
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 1,
            },
            &[spell],
        );

        assert!(matches!(
            events.as_slice(),
            [MagicEvent::MagicCommandRejected { reason }]
                if reason == &MagicError::ResistantSpellUnavailable.to_string()
        ));
    }

    #[test]
    fn old_spell_cast_resolution_defaults_to_no_fierce_spell_increase() {
        let old_resolution = r#"(spell: "spell.protego", slot_level: Some(1), character_level: 3, free_cast_resource: None, metamagic_options: [], sorcery_point_resource: None, sorcery_points_spent: 0, effects: [])"#;

        let resolution: super::SpellCastResolution =
            ron::from_str(old_resolution).expect("older cast events should remain readable");

        assert_eq!(resolution.fierce_spell_level_increase, 0);
        assert_eq!(resolution.resistant_spell_level_increase, 0);
        assert!(!resolution.heightened_first_save);
        assert!(!resolution.quickened_spell);
        assert!(resolution.quickened_spell_action_cantrip_only);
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
                roll_mode: crate::RollMode::Normal,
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
                on_miss,
                half_damage_on_miss,
                merge_upcast_damage_with_base,
                on_miss_upcast,
                on_hit_cantrip_scaling,
                additional_attacks_upcast,
                ..
            } if on_miss.is_empty()
                && !half_damage_on_miss
                && !merge_upcast_damage_with_base
                && on_miss_upcast.is_empty()
                && on_hit_cantrip_scaling.is_empty()
                && additional_attacks_upcast.is_empty()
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
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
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

        super::scaling::apply_slot_upcast(&spell, 3, &mut effects);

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
    fn area_spell_upcasting_expands_radius_and_shared_damage_expression() {
        let mut spell = spell("test.spell.confringo", 3);
        let damage = SpellEffect::Damage {
            dice: vec![DiceGroup { count: 8, sides: 6 }],
            damage_type: id("test.damage.fire"),
            double_damage_to_magic_resistance: false,
        };
        spell.effects = vec![SpellEffect::Area {
            radius_feet: 10,
            radius_feet_per_slot_above: 5,
            push_non_center_on_failure_feet: None,
            effects: vec![SpellEffect::SavingThrow {
                ability: id("core.ability.dexterity"),
                on_success: vec![damage.clone()],
                on_failure: vec![damage],
                half_damage_on_success: true,
                upcast: vec![SpellUpcastStep {
                    slot_level: 4,
                    additional_effects: vec![SpellEffect::Damage {
                        dice: vec![DiceGroup { count: 1, sides: 6 }],
                        damage_type: id("test.damage.fire"),
                        double_damage_to_magic_resistance: false,
                    }],
                }],
            }],
        }];
        assert!(spell.has_valid_effects());

        let mut effects = spell.effects.clone();
        super::scaling::apply_slot_upcast(&spell, 4, &mut effects);

        assert!(matches!(
            effects.as_slice(),
            [SpellEffect::Area {
                radius_feet: 15,
                radius_feet_per_slot_above: 0,
                effects,
                ..
            }] if matches!(effects.as_slice(),
                [SpellEffect::SavingThrow { on_success, on_failure, .. }]
                    if matches!(on_success.as_slice(),
                        [SpellEffect::Damage { dice, .. }]
                            if dice == &[DiceGroup { count: 9, sides: 6 }])
                        && matches!(on_failure.as_slice(),
                            [SpellEffect::Damage { dice: failed_dice, .. }]
                                if failed_dice == &[DiceGroup { count: 9, sides: 6 }]))
        ));
    }

    #[test]
    fn immobulus_upcasting_expands_its_shared_pool_and_duration() {
        let mut spell = spell("test.spell.immobulus", 2);
        spell.effects = vec![SpellEffect::HitPointBudgetAreaCondition {
            radius_feet: 15,
            include_caster: false,
            dice: vec![DiceGroup {
                count: 7,
                sides: 10,
            }],
            dice_per_slot_above_base: Some(DiceGroup {
                count: 2,
                sides: 10,
            }),
            condition: id("test.condition.immobulus"),
            rounds: 1,
            rounds_per_two_slots_above_base: 1,
        }];
        assert!(spell.has_valid_effects());

        for (slot_level, expected_dice, expected_rounds) in
            [(2, 7, 1), (3, 9, 1), (4, 11, 2), (5, 13, 2)]
        {
            let effects = super::spell_effects_for_cast_level(&spell, slot_level, 5)
                .expect("the configured spell slot is valid");
            assert!(
                matches!(effects.as_slice(), [SpellEffect::HitPointBudgetAreaCondition {
                dice,
                dice_per_slot_above_base: None,
                rounds,
                rounds_per_two_slots_above_base: 0,
                ..
            }] if dice.iter().map(|group| group.count).sum::<u8>() == expected_dice
                && dice.iter().all(|group| group.sides == 10)
                && *rounds == expected_rounds)
            );
        }
    }

    #[test]
    fn area_spell_requires_a_positive_radius_and_matching_damage_branches() {
        let damage = SpellEffect::Damage {
            dice: vec![DiceGroup { count: 8, sides: 6 }],
            damage_type: id("test.damage.fire"),
            double_damage_to_magic_resistance: false,
        };
        let mut spell = spell("test.spell.confringo", 3);
        spell.effects = vec![SpellEffect::Area {
            radius_feet: 0,
            radius_feet_per_slot_above: 5,
            push_non_center_on_failure_feet: None,
            effects: vec![SpellEffect::SavingThrow {
                ability: id("core.ability.dexterity"),
                on_success: vec![damage.clone()],
                on_failure: vec![damage],
                half_damage_on_success: true,
                upcast: Vec::new(),
            }],
        }];
        assert!(!spell.has_valid_effects());

        let SpellEffect::Area {
            radius_feet,
            effects,
            ..
        } = &mut spell.effects[0]
        else {
            unreachable!("the test spell should contain an area effect")
        };
        *radius_feet = 10;
        let SpellEffect::SavingThrow { on_failure, .. } = &mut effects[0] else {
            unreachable!("area spells should save once")
        };
        let [SpellEffect::Damage { dice, .. }] = on_failure.as_mut_slice() else {
            unreachable!("the test failure branch should contain damage")
        };
        dice[0].count = 7;
        assert!(!spell.has_valid_effects());
    }

    #[test]
    fn older_area_rules_and_applications_default_the_new_push_fields() {
        let effect: SpellEffect =
            ron::from_str("Area(radius_feet: 10, radius_feet_per_slot_above: 5, effects: [])")
                .expect("older area spell data should deserialize");
        assert!(matches!(
            effect,
            SpellEffect::Area {
                push_non_center_on_failure_feet: None,
                ..
            }
        ));

        let application: crate::AreaTargetApplication =
            ron::from_str("(target: Player, effects: [])")
                .expect("older area target snapshots should deserialize");
        assert_eq!(application.push, None);
    }

    #[test]
    fn old_damage_applications_default_to_a_single_damage_multiplier() {
        let current = SpellEffectApplication::Damage {
            concentration_save: None,
            target: crate::CombatTarget::Enemy,
            damage_type: id("test.damage.necrotic"),
            bonus_dice: Vec::new(),
            roll: DiceRoll {
                request: DiceRollRequest {
                    label: "Conjunctivia damage".to_owned(),
                    dice: vec![DiceGroup { count: 1, sides: 6 }],
                    modifier: 0,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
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
            damage_resisted: false,
            damage_vulnerable: false,
            damage_immune: false,
            previous_hit_points: 10,
            current_hit_points: 4,
        };
        let serialized = ron::ser::to_string(&current).expect("application should serialize");
        let old = serialized
            .replace("damage_multiplier:2,", "")
            .replace("damage_resisted:false,", "")
            .replace("damage_vulnerable:false,", "")
            .replace("damage_immune:false,", "");

        let restored: SpellEffectApplication =
            ron::from_str(&old).expect("older damage snapshots omit the multiplier");
        assert!(matches!(
            restored,
            SpellEffectApplication::Damage {
                damage_multiplier: 1,
                damage_resisted: false,
                bonus_dice,
                ..
            } if bonus_dice.is_empty()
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
    fn saving_throw_cantrip_scales_damage_inside_the_selected_branches() {
        let damage = SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup { count: 1, sides: 6 }],
            damage_type: id("test.damage.cold"),
        };
        let mut cold = spell("test.spell.cold", 0);
        cold.effects = vec![SpellEffect::SavingThrow {
            ability: id("core.ability.constitution"),
            on_success: Vec::new(),
            on_failure: vec![damage.clone()],
            half_damage_on_success: false,
            upcast: Vec::new(),
        }];
        cold.cantrip_scaling = [5, 11, 17]
            .into_iter()
            .map(|character_level| CantripScale {
                character_level,
                additional_effects: vec![damage.clone()],
            })
            .collect();
        for (level, expected_dice) in [(1, 1), (5, 2), (11, 3), (17, 4)] {
            let mut effects = cold.effects.clone();
            super::scaling::apply_cantrip_scaling(&cold, &mut effects, level);
            assert!(matches!(
                effects.as_slice(),
                [SpellEffect::SavingThrow { on_success, on_failure, .. }]
                    if on_success.is_empty()
                        && matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, .. }]
                            if dice == &[DiceGroup { count: expected_dice, sides: 6 }])
            ));
        }
        if let [SpellEffect::SavingThrow { on_success, .. }] = cold.effects.as_mut_slice() {
            on_success.push(damage);
        }
        let mut effects = cold.effects.clone();
        super::scaling::apply_cantrip_scaling(&cold, &mut effects, 5);
        assert!(matches!(
            effects.as_slice(),
            [SpellEffect::SavingThrow { on_success, on_failure, .. }]
                if [on_success, on_failure].iter().all(|branch|
                    matches!(branch.as_slice(), [SpellEffect::Damage { dice, .. }]
                        if dice == &[DiceGroup { count: 2, sides: 6 }]))
        ));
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
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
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
