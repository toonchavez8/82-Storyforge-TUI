//! Core gameplay engine for Storyforge.
//!
//! This crate owns the game's state, command processing, event generation,
//! and deterministic simulation. User interfaces should interact with the
//! engine by dispatching `GameCommand`s and rendering the resulting
//! `GameState`.

mod character;
mod character_model;
mod combat;
mod command;
mod commerce;
mod consumable;
mod crafting;
mod creation;
mod dice;
mod economy;
mod engine;
mod id;
mod inventory;
mod item_command;
mod level_up;
mod loot;
mod magic;
mod quest;
mod rules;
mod state;
mod world;

pub use character::{
    Ability, AbilityScores, CastingStyle, CharacterError, PlayerCharacter, SpellSlotState,
    SpellcastingState, ability_modifier, proficiency_bonus,
};
pub use character_model::{
    CharacterAggregate, CharacterIdentity, CharacterOrigin, CharacterResource,
    CharacterSpellcasting, ClassLevel, DerivedCharacter, ability_adjustment_grants, apply_option,
    derive_character, derive_character_with_equipment, eligible_bonus_spells,
};
pub use combat::{
    CombatAction, CombatActor, CombatCondition, CombatOutcome, CombatState, CombatTarget,
    DuelCreatureKind, DuelOpponent, DuelSetup,
};
pub use command::{
    FlexibleCastingAction, GameCommand, LevelUpSelection, LevelUpSpellReplacement,
    SceneChoiceSelection,
};
pub use consumable::ItemUseResolution;
pub use crafting::{
    CraftOutcome, CraftedItemDefinition, CraftingCheckDefinition, CraftingCheckResult,
    CraftingCommand, CraftingError, CraftingEvent, CraftingIngredientPreview, CraftingPreview,
    CraftingRules, IngredientRequirement, RecipeDefinition, apply_crafting_events,
};
pub use creation::{
    AbilityGenerationMethod, CharacterCreationState, CharacterDraft, CharacterProblem,
    ConfiguredCreationOutcome, CreationCatalog, CreationCommand, CreationEngine, CreationEvent,
    CreationOutcome, CreationStage, apply_creation_events, complete_character,
    complete_configured_character, configured_creation_problems, creation_predicate_matches,
    creation_step_is_available, handle_creation_command, handle_creation_command_with_catalog,
};
pub use dice::{DiceGroup, DiceRoll, DiceRollRequest, RollMode, RolledDie, roll_dice};
pub use economy::{
    EconomyError, Money, PriceModifiers, PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt,
    Shop,
};
pub use engine::{
    GameEngine, apply_events, apply_events_with_crafting_and_quest_rules,
    apply_events_with_crafting_quest_rules_and_shop_locations, apply_events_with_crafting_rules,
    apply_events_with_crafting_rules_and_shop_locations, apply_events_with_game_rules,
    apply_events_with_inventory_rules, apply_events_with_magic_rules, handle_command,
    handle_command_with_inventory_rules, scene_condition_matches,
};
pub use id::{ContentId, IdError};
pub use inventory::{
    Equipment, EquipmentSlot, Inventory, InventoryError, InventoryItemRules, InventoryRules,
    ItemInstance, ItemInstanceId, ItemQuality,
};
pub use item_command::{
    ItemCommand, ItemEvent, apply_item_events, apply_item_events_with_character,
    apply_item_events_with_rules, handle_item_command, handle_item_command_with_character,
};
pub use loot::{
    LootContainer, LootEntry, LootError, LootReward, LootRules, LootSelection, LootTable,
};
pub use magic::{
    FlexibleCastingResolution, FlexibleCastingSlotSource, MagicCommand, MagicError, MagicEvent,
    MagicRules, SpellCastResolution, SpellEffectApplication, SpellPreparation, TargetedSpellCast,
    apply_magic_events,
};
pub use quest::{
    ObjectiveDefinition, ObjectiveState, QuestCategory, QuestCondition, QuestDefinition,
    QuestError, QuestEvaluation, QuestEvent, QuestFacts, QuestProgress, QuestRules,
    QuestSchoolCommand, QuestSchoolEvent, QuestState, evaluate_quest,
};
pub use rules::{
    AbilityAdjustmentGrant, AbilityDefinition, AtomicEffect, BonusSpellGrant, BonusSpellSourceKind,
    CantripScale, CharacterChoiceKind, CharacterOptionDefinition, CharacterSheetDefinition,
    ClassDefinition, ClassMagicProfile, ClassMagicProgression, ClassMagicValue,
    ConditionDefinition, CreationCategoryDefinition, CreationStepDefinition, CreationStepKind,
    DerivedDefinition, ExperienceRules, FeatureDefinition, FierceSpellProfile,
    FlexibleCastingProfile, ItemDefinition, ItemKind, ItemUseEffect, LevelUpChoiceGrant,
    MetamagicOptionRules, MetamagicPointCost, MetamagicTransformation, OptionDetailBlock,
    ProficiencyDomain, ResourceDefinition, RuleFormula, RulePredicate, RuleValue, RulesEdition,
    RulesetCapabilities, RulesetCatalog, SceneStatus, SheetFieldDefinition, SheetFieldKind,
    ShortRestResourceRecovery, SkillDefinition, SpellAttackUpcastStep, SpellCasting,
    SpellCastingTime, SpellDefinition, SpellEffect, SpellGrant, SpellSlotProgression, SpellTargets,
    SpellUpcastStep,
};
pub use state::{
    AbilityCheckDefinition, CheckResult, ExperienceAward, GameEvent, GameState, SceneCondition,
    SceneEffect,
};
pub use world::{
    JourneySetup, JourneyState, ScheduleHookSetup, TravelEventSetup, WorldClock, WorldState,
};
