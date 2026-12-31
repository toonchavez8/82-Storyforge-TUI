//! Core gameplay engine for Storyforge.
//!
//! This crate owns the game's state, command processing, event generation,
//! and deterministic simulation. User interfaces should interact with the
//! engine by dispatching `GameCommand`s and rendering the resulting
//! `GameState`.

mod aging;
mod appearance;
mod campaign_progress;
mod character;
mod character_model;
mod cipher;
mod combat;
mod command;
mod commerce;
mod companion;
mod companion_world;
mod consumable;
mod crafting;
mod creation;
mod dice;
mod economy;
mod ending;
mod engine;
mod exam;
mod faction;
mod feature_choices;
mod hunting;
mod id;
mod inventory;
mod item_command;
mod level_up;
mod loot;
mod lunar;
mod magic;
mod magic_sense;
mod memory;
mod metamorph;
mod physical;
mod puzzle;
mod puzzle_kind;
mod quest;
mod recipe_choices;
mod regions;
mod relationship;
mod residence;
mod rules;
mod school;
mod secret;
mod state;
mod substance;
mod vision;
mod weapon_mastery;
mod world;

pub use aging::{AgingState, MagicalAging, TemporaryAge};

pub use vision::{
    AmbientLight, SeenSubject, VisionMode, VisualObservation, VisualSubject, darkvision_range,
};

pub use hunting::{
    CreatureDirection, CreatureLocation, CreatureTrackKind, CreatureTracks, HuntedTracking,
};
pub use magic_sense::{
    MagicBarrier, MagicBarrierMaterial, MagicSenseProfile, MagicSenseState, MagicSource,
};
pub use residence::ResidenceDefinition;
pub use substance::{SubstanceInteraction, SubstanceReaction};

pub use campaign_progress::{
    ArcFactionVariant, ArcTransitionPreview, CampaignArc, CampaignChange, CampaignCommand,
    CampaignCondition, CampaignDefinition, CampaignEvent, CampaignLocationPack, CampaignProgress,
    CampaignRules, DecisionDefinition, DecisionRecord, PressureDefinition, PressureEffect,
    PressureThreshold,
};
pub use character::{
    Ability, AbilityScores, CastingStyle, CharacterError, PlayerCharacter, SpellSlotState,
    SpellcastingState, ability_modifier, proficiency_bonus,
};
pub use character_model::{
    CharacterAggregate, CharacterIdentity, CharacterOrigin, CharacterResource,
    CharacterSpellcasting, ClassLevel, DerivedCharacter, ability_adjustment_grants, apply_option,
    derive_character, derive_character_with_equipment, eligible_bonus_spells,
};
pub use cipher::{
    CipherAccess, CipherDefinition, DiscoveredCipher, WrittenCipher, can_write_ciphers,
};
pub use combat::{
    ActionSurgePhase, AdditionalOpponentState, AiAction, AiActionScore, AiCandidate, AiDecision,
    AiGoalCondition, AiGoalDefinition, AiGoalKind, AiGoalScore, AiObservedAction, AiPersonality,
    AiProfile, AiView, AiWeights, AllyId, BattlefieldActor, BattlefieldDefinition,
    BattlefieldState, BossAction, BossActionChanges, BossDefinition, BossEntryEffect,
    BossPhaseDefinition, BossPhaseTrigger, CombatAction, CombatActor, CombatArea, CombatAreaKind,
    CombatCondition, CombatLifeState, CombatObjectiveDefinition, CombatObjectiveKind,
    CombatOutcome, CombatReactionPrompt, CombatReactionTrigger, CombatState, CombatTarget,
    CombatantSnapshot, ConcentrationSave, CounterDefinition, Cover, CoverArea, CoverRules,
    CreatureSize, DroppedDuelObject, DuelAllyDefinition, DuelAllyState, DuelCreatureKind,
    DuelHostileSpellAction, DuelMovement, DuelMovementEnvironment, DuelObjectDirection,
    DuelOpponent, DuelOpponentAttack, DuelOpponentDefinition, DuelSetup, HazardDefinition,
    HeldDuelObject, HostileSpellCast, HostileSpellDeflection, HostileSpellcastingSave,
    InteractableDefinition, MagicalHazardCondition, MoraleDefinition, MoraleIntimidation,
    MoraleState, OpponentId, PendingAdditionalOpponentConditionForesight,
    PendingAdditionalOpponentForesight, PendingCleaveAttack, PendingCombatDamage,
    PendingConditionResistance, PendingDelayedSpell, PendingEnemyAttack, PendingEnemySpell,
    PendingHazardResistance, PendingHostileDelayedSpell, PendingProtectionAttack, RestInterruption,
    SummonDefinition, SummonedAlly, SurrenderDemandStatus, SurrenderResponse, SurrenderStatus,
    SustainedCast, TacticalDefinition, TacticalZone, TemporaryExhaustionState, TimedThreat,
    ZoneVisibility, choose_ai_action, choose_ai_action_with_goals,
    hostile_spell_effects_need_attack_bonus, hostile_spell_effects_need_casting_ability_modifier,
    hostile_spell_effects_supported, hostile_spell_effects_supported_with_attack_bonus,
    hostile_spell_effects_supported_with_caster_stats,
};
pub use command::{
    FlexibleCastingAction, GameCommand, LevelUpSelection, LevelUpSpellReplacement,
    LongRestCantripExchange, LongRestMasteryExchange, SceneChoiceSelection, ShortRestSpellExchange,
};
pub use companion::{
    CompanionAction, CompanionAid, CompanionApproval, CompanionCommand, CompanionControl,
    CompanionConversation, CompanionDefinition, CompanionEvent, CompanionProposal,
    CompanionQuestRequirement, CompanionRecord, CompanionRules, CompanionState, CompanionStatus,
    CompanionStrike, CompanionTactic, CompanionTurn, ConversationOffer, ConversationTrigger,
    DeparturePolicy,
};
pub use companion_world::*;
pub use consumable::{
    ItemConditionRemovalResolution, ItemStabilizationResolution, ItemTimedConditionResolution,
    ItemUseResolution,
};
pub use crafting::{
    CraftOutcome, CraftedItemDefinition, CraftingCheckDefinition, CraftingCheckResult,
    CraftingCommand, CraftingError, CraftingEvent, CraftingIngredientPreview, CraftingPermission,
    CraftingPreview, CraftingRules, IngredientQuality, IngredientQualityProfile,
    IngredientRequirement, PotionDeconstruction, PotionDeconstructionResolution, RecipeDefinition,
    apply_crafting_events, potion_quality_outcome,
};
pub use creation::{
    AbilityGenerationMethod, CharacterCreationState, CharacterDraft, CharacterProblem,
    ConfiguredCreationOutcome, CreationCatalog, CreationCommand, CreationEngine, CreationEvent,
    CreationOutcome, CreationStage, apply_creation_events, complete_character,
    complete_configured_character, configured_creation_problems,
    creation_option_prerequisites_match, creation_predicate_matches, creation_step_is_available,
    handle_creation_command, handle_creation_command_with_catalog,
};
pub use dice::{
    DiceGroup, DiceRoll, DiceRollRequest, HitDieReroll, RollMode, RolledDie, roll_dice,
};
pub use economy::{
    EconomyError, Money, PriceModifiers, PurchaseQuote, PurchaseReceipt, SaleQuote, SaleReceipt,
    Shop,
};
pub use ending::{
    CompanionEpilogue, CompanionEpilogueVariant, EndingDefinition, Epilogue, FactionEpilogue,
    FactionEpilogueVariant, ResolvedEnding,
};
pub use engine::{
    GameEngine, HostileSpellInterruptionOptions, SpellDeflectionOptions,
    TargetedSpellReactionOptions, apply_events, apply_events_with_campaign_rules,
    apply_events_with_crafting_and_quest_rules,
    apply_events_with_crafting_quest_rules_and_shop_locations, apply_events_with_crafting_rules,
    apply_events_with_crafting_rules_and_shop_locations, apply_events_with_game_rules,
    apply_events_with_inventory_rules, apply_events_with_magic_rules,
    apply_events_with_social_rules, handle_command, handle_command_with_inventory_rules,
    hostile_spell_interruption_options, scene_condition_matches,
    scene_condition_matches_with_relationships, spell_deflection_options,
    targeted_spell_reaction_options,
};
pub use exam::{
    ExamAttendance, ExamCommand, ExamDefinition, ExamNotes, ExamOption, ExamProgress, ExamResult,
    ExamScore, ExamTransition,
};
pub use faction::{
    FactionAction, FactionCommand, FactionDefinition, FactionEvent, FactionGroup, FactionRules,
    FactionState, ReputationChange, ReputationEntry, ReputationRank, SocialRules,
};
pub use feature_choices::available_deferred_feature_choices;
pub use id::{ContentId, IdError};
pub use inventory::{
    Equipment, EquipmentSlot, Inventory, InventoryError, InventoryItemRules, InventoryRules,
    ItemInstance, ItemInstanceId, ItemQuality,
};
pub use item_command::{
    ItemCommand, ItemEvent, apply_item_events, apply_item_events_with_character,
    apply_item_events_with_rules, apply_starting_item_claim, handle_item_command,
    handle_item_command_with_character,
};
pub use loot::{
    LootContainer, LootEntry, LootError, LootReward, LootRules, LootSelection, LootTable,
};
pub use lunar::{
    LunarRecoveryEffects, derive_character_in_state, derive_character_in_world,
    effective_exhaustion_levels, lunar_recovery_effects, lunar_transformation_alignment,
};
pub use magic::{
    AreaPushApplication, AreaTargetApplication, FlexibleCastingResolution,
    FlexibleCastingSlotSource, MagicCommand, MagicError, MagicEvent, MagicRules,
    SpellCastResolution, SpellEffectApplication, SpellPreparation, TargetedSpellCast,
    apply_magic_events, spell_effects_for_cast_level,
};
pub use memory::{
    AuraMemory, CipherMemory, ClassMemory, CompanionReturnMemory, DisguiseInspectionMemory,
    ExamMemory, HeardRumorMemory, HuntedTrackingMemory, MagicItemMemory, ObservationMemory,
    PuzzleHintMemory, QuestMemory, QuestMemoryChange, RecentMemories, RecipeMemory,
    ResidenceInvitationMemory, SceneCheckMemory, SceneMemory, TestimonyMemory, TrackStudyMemory,
    TravelEventMemory, recent_heard_rumors, recent_memories, recent_scene_memories,
    scene_recall_days,
};
pub use metamorph::MetamorphChange;
pub use physical::{CarryingLimits, CarryingRules};
pub use puzzle::{
    PuzzleCommand, PuzzleDefinition, PuzzleFlagChange, PuzzleHint, PuzzleItemCost, PuzzleProgress,
    PuzzleRune, PuzzleTransition,
};
pub use puzzle_kind::{LogicClue, PuzzleKind, PuzzlePair, PuzzleTranslation};
pub use quest::{
    ObjectiveDefinition, ObjectiveState, QuestCategory, QuestCondition, QuestDefinition,
    QuestError, QuestEvaluation, QuestEvent, QuestFacts, QuestProgress, QuestRules,
    QuestSchoolCommand, QuestSchoolEvent, QuestState, evaluate_quest,
};
pub use recipe_choices::available_deferred_recipe_choices;
pub use regions::*;
pub use relationship::{
    ActorDefinition, ActorState, AttitudeBand, AttitudeProfile, AttitudeThreshold, AttitudeWeight,
    AuraDisposition, GiftImpact, GiftPreference, GiftProfile, GiftReaction, GiftRecord,
    GiftResolution, Memory, MemoryDefinition, MemoryEmotion, MemoryRepeat, RelationshipAction,
    RelationshipAxis, RelationshipCommand, RelationshipEvent, RelationshipMilestone,
    RelationshipMilestoneKind, RelationshipRules, RelationshipState, VeelaCharmHarmSource,
    VeelaCharmRecord, VeelaCharmTarget, VisibleAura,
};
pub use rules::{
    AbilityAdjustmentGrant, AbilityDefinition, ArmorStrengthRequirement, AtomicEffect,
    BonusSpellGrant, BonusSpellSourceKind, CantripScale, CharacterChoiceKind,
    CharacterOptionDefinition, CharacterSheetDefinition, ClassDefinition, ClassMagicProfile,
    ClassMagicProgression, ClassMagicValue, ClassMulticlassEntry, ConditionAbilityCheckAdvantage,
    ConditionAbilityCheckDisadvantage, ConditionAbilityScoreFloor, ConditionDamageImmunity,
    ConditionDamageResistance, ConditionDamageVulnerability, ConditionDefinition,
    ConditionMovementTrigger, ConditionSaveTiming, ConditionSavingThrowAdvantageExcept,
    ConditionSkillCheckAdvantage, ConditionSkillCheckBonus, ConditionSkillCheckDisadvantage,
    ConditionTag, CreationCategoryDefinition, CreationStepDefinition, CreationStepKind,
    DerivedDefinition, ExhaustionEffects, ExhaustionPenalty, ExhaustionPenaltyEffect,
    ExhaustionRules, ExperienceRules, FeatureDefinition, FierceSpellProfile,
    FlexibleCastingProfile, HitDiceProfile, ItemConditionAntidote, ItemDefinition, ItemKind,
    ItemUseEffect, LevelUpChoiceGrant, MagicItemIdentification, MetamagicOptionRules,
    MetamagicPointCost, MetamagicTransformation, MovementRestriction, OptionDetailBlock,
    PreparedSpellCapacity, ProficiencyDomain, PullMode, ResistantSpellProfile, ResourceDefinition,
    RuleFormula, RulePredicate, RuleValue, RulesEdition, RulesetCapabilities, RulesetCatalog,
    SaveDamageOutcome, SavingThrowDamageAdjustment, SceneStatus, SheetFieldDefinition,
    SheetFieldKind, ShortRestHitDiceOptions, ShortRestResourceRecovery,
    ShortRestSlotRecoveryOptions, ShortRestSlotRecoveryProfile, SkillDefinition,
    SlotRecoveryBudget, SpellAttackUpcastStep, SpellCasting, SpellCastingTime,
    SpellConditionDurationOverride, SpellDefinition, SpellDelayedDamage, SpellEffect, SpellGrant,
    SpellReactionTrigger, SpellSlotProgression, SpellTag, SpellTargets, SpellUpcastStep,
    StabilizationCheck, SustainedAction, TemporaryExhaustionUpcast, ThrownWeaponRange,
    TimedConditionEndTrigger, TimedItemCondition, WeaponMasteryProperty, WeaponProfile,
};
pub use school::{
    ClassProgress, ClassSessionDefinition, ClassStatus, CohortDefinition, CohortPointAward,
    CohortStanding, PointEntry, SchoolRules, TrainingAward, TrainingChange, TrainingDefinition,
    TrainingProgress,
};
pub use secret::{
    SecretConfidence, SecretDefinition, SecretEvent, SecretJournalEntry, SecretKnowledge,
    SecretRules, SecretSource, SecretState, SecretTestimony,
};
pub use state::{
    AbilityCheckDefinition, AbilityCheckTag, CheckResult, CombatDamageAdjustment,
    ConditionSuppression, ExperienceAward, GameEvent, GameState, SceneCondition, SceneEffect,
    StealthOpeningDefinition, StealthOpeningOutcome,
};
pub use world::{
    DirectionKnowledge, FullMoonNight, JourneySetup, JourneyState, LunarCycle, ScheduleHookSetup,
    SolarEvent, SolarEventTiming, TravelEventSetup, TravelPace, TravelPaceCheckModifier,
    TravelPaceRules, WorldClock, WorldState,
};
pub mod simulation;
