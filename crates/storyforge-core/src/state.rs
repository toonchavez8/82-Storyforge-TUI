use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Ability, CharacterAggregate, CombatAction, CombatActor, CombatCondition, CombatOutcome,
    CombatState, CombatTarget, ContentId, CraftingEvent, DiceRoll, DuelSetup, Equipment,
    FlexibleCastingResolution, Inventory, ItemEvent, JourneyState, MagicEvent, Money,
    PlayerCharacter, RollMode, ScheduleHookSetup, Shop, TargetedSpellCast, TravelEventSetup,
    WorldState,
};

/// Represents the current state of an active game session.
///
/// This structure contains the gameplay state needed to resume or save a run,
/// including character aggregates, inventory, equipment, combat, and world time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Identifier of the scene currently being shown to the player.
    pub active_scene: ContentId,

    /// Index of the currently highlighted choice within the active scene.
    ///
    /// The UI updates this as the player navigates the available options.
    pub selected_choice: usize,

    /// Number of turns that have elapsed since the game started.
    ///
    /// This can be used for gameplay logic, scripting, or analytics.
    pub turn: u64,

    /// Chronological record of gameplay events that have occurred.
    ///
    /// This is useful for debugging, replay systems, or displaying a history
    /// to the player.
    pub event_log: Vec<GameEvent>,

    /// Finished player character installed after creation confirmation.
    pub player_character: Option<PlayerCharacter>,

    /// Ruleset-aware source character aggregate.
    #[serde(default)]
    pub character: Option<CharacterAggregate>,

    /// Seed used by the gameplay random stream.
    #[serde(default)]
    pub rng_seed: u64,

    /// Number of random values already consumed from the gameplay stream.
    #[serde(default)]
    pub rng_counter: u64,

    /// Story flags set by resolved scene effects.
    #[serde(default)]
    pub flags: BTreeMap<String, i32>,

    /// Scenes entered in order, including the starting scene.
    #[serde(default)]
    pub scene_history: Vec<ContentId>,

    /// Most recent visible ability-check result.
    #[serde(default)]
    pub last_check: Option<CheckResult>,

    /// Active or most recently completed duel state.
    #[serde(default)]
    pub combat: Option<CombatState>,

    /// Stack and unique-item inventory owned during gameplay.
    #[serde(default)]
    pub inventory: Inventory,

    /// Equipped unique-item instances.
    #[serde(default)]
    pub equipment: Equipment,

    /// Currency balance in the active campaign's smallest unit.
    #[serde(default)]
    pub money: Money,

    /// Campaign shops and their persistent stock revisions.
    #[serde(default)]
    pub shops: BTreeMap<ContentId, Shop>,

    /// One-time loot containers already collected in this save.
    #[serde(default)]
    pub claimed_loot_containers: BTreeSet<ContentId>,

    /// Named XP rewards already granted during the campaign.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub claimed_experience_awards: BTreeSet<ContentId>,

    /// Persistent quest and objective progress keyed by stable quest ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quests: BTreeMap<ContentId, crate::QuestProgress>,

    /// Recipes the character has learned through campaign content.
    #[serde(default)]
    pub known_recipes: BTreeSet<ContentId>,

    /// Conditions that expire on the next scene entry.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_conditions: BTreeMap<ContentId, String>,

    /// Serializable world, clock, and journey aggregate.
    #[serde(default)]
    pub world: Option<WorldState>,
}

impl GameState {
    /// Creates a new game state starting at the given scene.
    ///
    /// # Parameters
    ///
    /// * `active_scene` - The first scene that should become active.
    ///
    /// # Returns
    ///
    /// A fresh `GameState` where:
    /// - the supplied scene becomes the active scene
    /// - the first choice is selected (`0`)
    /// - the turn counter starts at `0`
    /// - the event log is empty
    /// - inventory and equipment are empty
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(active_scene: ContentId) -> Self {
        let scene_history = vec![active_scene.clone()];
        Self {
            active_scene,

            // Start by highlighting the first available choice.
            // Should always be valid index into the scene's choice list.
            selected_choice: 0,

            // No turns have elapsed yet.
            // should never decrease
            turn: 0,

            // No gameplay events have occurred yet.
            // Should be ordered chronologically.
            event_log: Vec::new(),

            player_character: None,
            character: None,
            rng_seed: 0,
            rng_counter: 0,
            flags: BTreeMap::new(),
            scene_history,
            last_check: None,
            combat: None,
            inventory: Inventory::default(),
            equipment: Equipment::default(),
            money: Money::ZERO,
            shops: BTreeMap::new(),
            claimed_loot_containers: BTreeSet::new(),
            claimed_experience_awards: BTreeSet::new(),
            quests: BTreeMap::new(),
            known_recipes: BTreeSet::new(),
            scene_conditions: BTreeMap::new(),
            world: None,
        }
    }

    /// Cumulative XP on the installed character, using the legacy sheet as a fallback.
    #[must_use]
    pub fn total_experience(&self) -> Option<u32> {
        self.character
            .as_ref()
            .map(|character| character.experience)
            .or_else(|| {
                self.player_character
                    .as_ref()
                    .map(|character| character.experience)
            })
    }
}

/// An XP award projected from a named pack reward and the prior total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceAward {
    /// Stable content identifier used to prevent claiming the same reward twice.
    pub reward: ContentId,
    /// Cumulative XP before the award.
    pub previous: u32,
    /// Cumulative XP after the award.
    pub current: u32,
}

/// Represents an action or notable occurrence during gameplay.
///
/// Events provide a history of what happened and can be used for debugging,
/// replay functionality, achievements, or analytics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    /// The player moved the cursor to a different choice.
    ///
    /// Stores the previously selected choice index.
    ChoiceSelectionChanged {
        /// Choice index before the selection changed.
        previous: usize,
        /// Choice index after the selection changed.
        current: usize,
    },

    /// The player attempted an action that could not be completed.
    ///
    /// The reason is intended for logging or developer diagnostics.
    CommandRejected {
        /// Human-readable explanation of why the command failed.
        reason: String,
    },

    /// The game's turn counter advanced.
    TurnAdvanced {
        /// The new current turn number.
        turn: u64,
    },

    /// The finished character entered the playable game aggregate.
    CharacterInstalled {
        /// Character now owned by the game state.
        character: Box<PlayerCharacter>,
    },

    /// Ruleset-aware character aggregate entered the game state.
    CharacterAggregateInstalled {
        /// Generic character aggregate.
        character: Box<CharacterAggregate>,
    },

    /// One class level and its choices were applied atomically.
    CharacterLeveledUp {
        /// Requested spell choices, including the source class.
        selection: Box<crate::LevelUpSelection>,
        /// Class level before this event.
        previous_level: u8,
        /// Class level after this event.
        current_level: u8,
        /// Replay-checked spell learning and slot recalculation events.
        magic_events: Vec<MagicEvent>,
        /// The recorded hit die roll when the player chose to roll.
        #[serde(default)]
        hit_point_roll: Option<Box<DiceRoll>>,
    },

    /// Campaign world data entered the game aggregate.
    WorldInstalled {
        /// Initial world aggregate.
        world: Box<WorldState>,
    },

    /// A visible scene choice was resolved.
    SceneChoiceResolved {
        /// Stable choice identifier.
        choice_id: String,
    },

    /// A story flag was changed by a scene effect.
    FlagChanged {
        /// Flag key.
        key: String,
        /// New flag value.
        value: i32,
    },

    /// A recipe was learned from a campaign effect.
    RecipeLearned {
        /// Recipe now known by the player character.
        recipe: ContentId,
    },
    /// Granted a campaign's named XP reward.
    ExperienceAwarded(ExperienceAward),

    /// A scene ability check was rolled and resolved.
    AbilityCheckRolled {
        /// Ability used by the check.
        ability: Ability,
        /// Difficulty class.
        dc: u8,
        /// Selected d20 face retained for compatibility with earlier save logs.
        roll: u8,
        /// Combined ability and check modifier.
        modifier: i8,
        /// Final check total.
        total: i16,
        /// Whether the check met the DC.
        success: bool,
        /// Complete d20 dice result for the tray.
        #[serde(default)]
        dice: Option<Box<DiceRoll>>,
    },

    /// The active scene changed after a resolved choice.
    SceneEntered {
        /// Previous scene.
        from: ContentId,
        /// New scene.
        to: ContentId,
    },

    /// A generic dice request resolved through the gameplay stream.
    DiceRolled {
        /// Complete dice result for the tray and replay log.
        roll: Box<DiceRoll>,
    },

    /// A duel became active.
    CombatStarted {
        /// Installed combat state.
        combat: Box<CombatState>,
    },
    /// A player action was selected in combat.
    CombatActionDeclared {
        /// Selected action.
        action: CombatAction,
    },
    /// A targeted spell and its effects resolved as one replay-checked event.
    TargetedSpellCast(Box<TargetedSpellCast>),
    /// One content-authored enemy spell action resolved against the duel.
    CombatHostileSpellCast(Box<crate::HostileSpellCast>),
    /// The player deflected a pending hostile spell as a reaction.
    CombatHostileSpellDeflected(Box<crate::HostileSpellDeflection>),
    /// The player spent a long-rest use to resist one condition from a hostile spell.
    CombatConditionResisted {
        /// Spell that applied the resisted condition.
        source_spell: ContentId,
        /// Condition removed from the player.
        condition: ContentId,
        /// Once-per-long-rest resource consumed by the reaction.
        resource: ContentId,
        /// Resource value before the reaction.
        previous_resource: crate::CharacterResource,
        /// Resource value after the reaction.
        current_resource: crate::CharacterResource,
        /// Combat conditions before resistance.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Combat conditions after resistance.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// An attack roll resolved against an armor class.
    CombatAttackResolved {
        /// Attacking combatant.
        attacker: CombatActor,
        /// Final attack total.
        total: i16,
        /// Defense that was tested.
        target_ac: u8,
        /// Whether the attack hit.
        hit: bool,
    },
    /// A player grapple contest resolved against the duel opponent.
    ///
    /// The enclosing combat command replay verifies the rolls, totals, and
    /// resulting condition snapshot against the ruleset and saved RNG stream.
    CombatGrappleResolved {
        /// Player's Strength (Athletics) check total.
        player_total: i16,
        /// Opponent's chosen Strength (Athletics) or Dexterity (Acrobatics) total.
        opponent_total: i16,
        /// Ability selected for the opponent's contest.
        opponent_ability: ContentId,
        /// Whether the player won the contest; ties keep the current state.
        success: bool,
        /// Conditions before the grapple attempt.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after the grapple attempt.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A ruleset-defined creature charm action resolved against the duel opponent.
    ///
    /// Replay verifies the feature, resource snapshots, save, and resulting
    /// condition list against the active ruleset and saved random stream.
    CombatCharmResolved {
        /// Feature whose typed charm action was used.
        feature: ContentId,
        /// Long-rest resource consumed by the action.
        resource: ContentId,
        /// Resource amount before the action.
        previous_resource: crate::CharacterResource,
        /// Resource amount after the action.
        current_resource: crate::CharacterResource,
        /// Opponent's saving throw.
        roll: Box<DiceRoll>,
        /// Saving throw DC from the feature's formula.
        dc: u8,
        /// Whether the opponent succeeded on the save.
        success: bool,
        /// Combat conditions before the save result was applied.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Combat conditions after the save result was applied.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// Conditions that end when a player-caused damage event harms the opponent.
    CombatConditionsEndedByDamage {
        /// Conditions before damage ended the matching effects.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after ending effects whose rules say harm breaks them.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A player disarm contest resolved against one opponent-held object.
    ///
    /// Replay recomputes the player and opponent checks, then verifies the
    /// held-object and dropped-object snapshots before changing combat state.
    CombatDisarmResolved {
        /// Object selected from the opponent's held-object list.
        object: crate::HeldDuelObject,
        /// Player's Strength (Athletics) check total.
        player_total: i16,
        /// Opponent's chosen Strength or Dexterity check total.
        opponent_total: i16,
        /// Ability selected for the opponent's defense check.
        opponent_ability: ContentId,
        /// Roll mode applied to the opponent's defense check.
        #[serde(default)]
        opponent_mode: crate::RollMode,
        /// Whether the player won the contest; ties keep the object.
        success: bool,
        /// Opponent-held objects before the contest.
        previous_held_objects: Vec<crate::HeldDuelObject>,
        /// Opponent-held objects after the contest.
        current_held_objects: Vec<crate::HeldDuelObject>,
        /// Duel objects on the ground before the contest.
        previous_dropped_objects: Vec<crate::DroppedDuelObject>,
        /// Duel objects on the ground after the contest.
        current_dropped_objects: Vec<crate::DroppedDuelObject>,
    },
    /// A player resolved a pack-configured skill check to stabilize a downed
    /// combatant carrying the named condition.
    CombatStabilizationCheckResolved {
        /// Active condition that granted the check.
        condition: ContentId,
        /// Check total after ability, proficiency, and skill modifiers.
        total: i16,
        /// Difficulty class configured by the ruleset.
        dc: u8,
        /// Whether the check succeeded.
        success: bool,
        /// Target hit points before resolving the check.
        previous_hit_points: i32,
        /// Target hit points after resolving the check.
        current_hit_points: i32,
    },
    /// A grappled opponent and the player rolled a new escape contest.
    GrappleEscapeContestResolved {
        /// Grappled condition being tested.
        condition: ContentId,
        /// Ability chosen by the opponent for its escape check.
        opponent_ability: ContentId,
        /// Opponent's Strength (Athletics) or Dexterity (Acrobatics) check.
        opponent_check: Box<DiceRoll>,
        /// Grappler's Strength (Athletics) check.
        player_check: Box<DiceRoll>,
        /// Whether the opponent beat the player's check and escaped.
        success: bool,
    },
    /// An attack hit and is paused while the player can use a reaction.
    CombatReactionOffered {
        /// Saved attack data and currently available reaction spells.
        pending: Box<crate::PendingEnemyAttack>,
    },
    /// A hostile spell was paused for a possible spell reaction.
    CombatHostileSpellReactionOffered {
        /// Spell cast facts and the original targeted/area combatants.
        pending: Box<crate::PendingEnemySpell>,
    },
    /// The player declined the current combat reaction window.
    CombatReactionDeclined,
    /// Damage was applied to a combatant.
    CombatDamageApplied {
        /// Damaged combatant.
        target: CombatTarget,
        /// Damage after the roll.
        amount: i32,
        /// Remaining hit points.
        remaining_hp: i32,
        /// Save to retain concentration after nonlethal damage to the caster.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        concentration_save: Option<Box<crate::ConcentrationSave>>,
        /// Typed adjustment used for an enemy basic attack, when present.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_adjustment: Option<Box<CombatDamageAdjustment>>,
    },
    /// The player's one-use item was consumed.
    CombatItemConsumed,
    /// A first-level spell slot was spent.
    CombatSpellSlotSpent {
        /// Slot level spent.
        level: u8,
    },
    /// The player recovered hit points from an item.
    CombatPlayerHealed {
        /// New player hit points.
        hp: i32,
    },
    /// The player spent a Hit Die and a Magical Adrenaline use to heal.
    MagicalAdrenalineUsed {
        /// Hit Die result, including the Constitution modifier.
        roll: Box<crate::DiceRoll>,
        /// Hit Die pool before the use.
        previous_hit_dice: crate::CharacterResource,
        /// Hit Die pool after the use.
        current_hit_dice: crate::CharacterResource,
        /// Magical Adrenaline uses before the use.
        previous_uses: crate::CharacterResource,
        /// Magical Adrenaline uses after the use.
        current_uses: crate::CharacterResource,
        /// Player hit points before healing.
        previous_hp: i32,
        /// Player hit points after healing.
        current_hp: i32,
    },
    /// An escape check resolved.
    CombatEscapeResolved {
        /// Final escape total.
        total: i16,
        /// Escape DC.
        dc: u8,
        /// Whether the escape succeeded.
        success: bool,
    },
    /// A combat round completed.
    CombatRoundAdvanced {
        /// New round number.
        round: u32,
    },
    /// The player spent an action maintaining the listed dedicated spells.
    DedicationMaintained {
        /// Active dedicated spells that remain in force.
        spells: Vec<ContentId>,
    },
    /// The listed dedicated spells ended when their upkeep action was skipped.
    DedicationEnded {
        /// Dedicated spell sources whose conditions were removed.
        spells: Vec<ContentId>,
    },
    /// A combatant made a turn-timed save against an active condition.
    CombatConditionSaveResolved {
        /// Combatant that made the save.
        target: CombatTarget,
        /// Condition being tested.
        condition: ContentId,
        /// Recorded save roll.
        roll: Box<DiceRoll>,
        /// DC captured when the condition was applied.
        dc: u8,
        /// Turn timing of the recorded save.
        #[serde(default)]
        timing: crate::ConditionSaveTiming,
        /// Condition whose one-use penalty was consumed by this save, when any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// One-use penalty die rolled from another active condition, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
        /// Whether the condition ended on this save.
        success: bool,
    },
    /// A combatant resolved a condition's save triggered by moving.
    CombatConditionMovementSaveResolved {
        /// Combatant that moved and made the save.
        target: CombatTarget,
        /// Active condition that triggered the save.
        condition: ContentId,
        /// Recorded Dexterity or other authored saving throw.
        roll: Box<DiceRoll>,
        /// DC captured when the condition was applied.
        dc: u8,
        /// Condition whose one-use penalty was consumed by this save, when any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// One-use penalty die rolled from another active condition, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
        /// Whether the combatant succeeded on the save.
        success: bool,
    },
    /// The caster used the damage action granted by a sustained spell.
    SustainedSpellActionResolved {
        /// Source condition providing the action.
        condition: ContentId,
        /// Opponent's damage saving throw.
        save: Box<DiceRoll>,
        /// DC carried from the original cast.
        dc: u8,
        /// Whether the damage is halved.
        success: bool,
        /// Type of damage dealt.
        damage_type: ContentId,
    },
    /// The opponent spent its turn trying to escape a sustained condition.
    CombatConditionEscapeResolved {
        /// Condition the opponent attempted to escape.
        condition: ContentId,
        /// Strength or other authored ability check.
        check: Box<DiceRoll>,
        /// DC carried from the original cast.
        dc: u8,
        /// Whether the opponent broke free.
        success: bool,
    },
    /// The opponent spent its action to remove a condition that allows action removal.
    CombatConditionRemovedByAction {
        /// Combatant whose condition was removed.
        target: CombatTarget,
        /// Condition removed by spending the action.
        condition: ContentId,
        /// Condition title shown in the combat log.
        condition_title: String,
        /// Conditions before the action.
        previous_conditions: Vec<CombatCondition>,
        /// Conditions after removing the selected condition.
        remaining_conditions: Vec<CombatCondition>,
    },
    /// The player released concentration or dedication without using an action.
    ConcentrationReleased,
    /// A participant changed separation using voluntary movement.
    CombatMoved {
        /// Participant that moved.
        actor: CombatActor,
        /// Separation before moving.
        previous_distance_feet: u16,
        /// Separation after moving.
        current_distance_feet: u16,
        /// Movement spent by the participant, when recorded by this runtime.
        ///
        /// Older event logs omit this value; replay treats those moves as
        /// having spent the participant's full available movement.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        movement_spent_feet: Option<u16>,
    },
    /// A combatant spent movement to end Prone without moving to another position.
    CombatStoodUp {
        /// Participant that stood.
        actor: CombatActor,
        /// Movement charged for standing.
        movement_spent_feet: u16,
    },
    /// The duel reached a terminal result.
    CombatEnded {
        /// Terminal outcome.
        outcome: CombatOutcome,
        /// Setup is retained in the event for replay and diagnostics.
        setup: Box<DuelSetup>,
    },

    /// Raw RNG values consumed while selecting journey events.
    RandomValuesConsumed {
        /// Number of random values consumed.
        count: u64,
    },
    /// The world clock advanced.
    ClockAdvanced {
        /// Elapsed minutes.
        minutes: u32,
    },
    /// One minute passed while the player cast a ritual spell.
    ///
    /// The embedded clock events are replay-checked and applied before the
    /// spell effect. Keeping them in one event prevents a ritual from resolving
    /// without its time cost.
    RitualCastingTimeElapsed {
        /// Ritual spell being cast.
        spell: ContentId,
        /// World minute before the ritual time passed.
        previous_minute: u64,
        /// World minute after the ritual time passed.
        current_minute: u64,
        /// Clock and schedule events caused by the minute.
        clock_events: Vec<GameEvent>,
    },
    /// The player ended one finite world condition with an action.
    WorldConditionDismissed {
        /// Condition selected by the player.
        condition: ContentId,
        /// World conditions before dismissal.
        previous_conditions: Vec<CombatCondition>,
        /// World conditions after dismissal.
        current_conditions: Vec<CombatCondition>,
    },
    /// A journey was installed in the world state.
    JourneyStarted {
        /// Runtime journey with saved event selections.
        journey: Box<JourneyState>,
    },
    /// One journey segment completed.
    JourneyAdvanced {
        /// Completed segments.
        progress: u32,
        /// Total route segments.
        distance: u32,
    },
    /// A selected travel event fired.
    TravelEventTriggered {
        /// Segment that produced the event.
        segment: u32,
        /// Authored travel event.
        event: TravelEventSetup,
    },
    /// A clock-based story hook fired.
    ScheduleHookTriggered {
        /// Authored schedule hook.
        hook: ScheduleHookSetup,
    },
    /// The player arrived at a destination.
    TravelCompleted {
        /// Destination location.
        location: ContentId,
        /// Destination rest permission.
        can_rest: bool,
    },
    /// Begins a replay-checked batch of long-rest and spell-preparation events.
    LongRestPreparation {
        /// The prepared spell list selected for this rest.
        spells: Vec<ContentId>,
    },
    /// The player completed a rest action.
    Rested {
        /// Recovered player hit points.
        hp: i32,
        /// Exhaustion levels before the rest, when the active ruleset models them.
        #[serde(default)]
        previous_exhaustion_levels: Option<u8>,
        /// Exhaustion levels after the rest, when recovery conditions were met.
        #[serde(default)]
        exhaustion_levels: Option<u8>,
        /// Food and drink stack quantities consumed during the rest.
        #[serde(default)]
        provisions: BTreeMap<ContentId, (u32, u32)>,
        /// Long-rest resources restored from the active ruleset.
        #[serde(default)]
        resources: BTreeMap<ContentId, crate::CharacterResource>,
        /// Spell slots restored by the rest.
        #[serde(default)]
        spell_slots: BTreeMap<u8, crate::CharacterResource>,
        /// Temporary slots remaining after the long-rest expiry rule.
        #[serde(default)]
        temporary_spell_slots: BTreeMap<u8, u8>,
    },
    /// The player completed a one-hour short rest.
    ShortRested {
        /// Short-rest resources restored from the active ruleset.
        #[serde(default)]
        resources: BTreeMap<ContentId, crate::CharacterResource>,
    },

    /// A stack inventory command was resolved or rejected.
    Item(Box<ItemEvent>),

    /// A spellcasting command was resolved or rejected.
    Magic(Box<Vec<MagicEvent>>),

    /// Flexible Casting changed Sorcery Points and spell-slot availability.
    FlexibleCastingResolved {
        /// Replay-checked resource and slot snapshots.
        resolution: Box<FlexibleCastingResolution>,
    },

    /// A recipe was completed or rejected by the crafting rules.
    Crafting(Box<CraftingEvent>),

    /// Quest progress changed through a replay-checked root command.
    QuestSchool(Box<crate::QuestSchoolEvent>),
}

/// Resistance facts recorded when a typed basic attack damages a duel combatant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatDamageAdjustment {
    /// Damage type used by the attack.
    pub damage_type: crate::ContentId,
    /// Rolled damage before resistance.
    pub rolled_damage: i32,
    /// Whether the target's active resistance rules reduced this damage type.
    pub resisted: bool,
    /// Whether one active vulnerability doubled this damage type.
    #[serde(default)]
    pub vulnerable: bool,
    /// Whether an active immunity prevented this damage type.
    #[serde(default)]
    pub immune: bool,
}

/// Condition that controls whether a choice is available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneCondition {
    /// Requires a story flag to equal a value.
    FlagEquals {
        /// Flag key.
        key: String,
        /// Required value.
        value: i32,
    },
}

/// State change caused by a resolved scene choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneEffect {
    /// Sets a story flag.
    SetFlag {
        /// Flag key.
        key: String,
        /// New value.
        value: i32,
    },
    /// Adds a delta to a story flag.
    AddFlag {
        /// Flag key.
        key: String,
        /// Value delta.
        amount: i32,
    },
    /// Adds a campaign recipe to the character's known recipes.
    LearnRecipe {
        /// Recipe to learn.
        recipe: ContentId,
    },
    /// Grants a named XP reward from the active ruleset's experience catalog.
    AwardExperience {
        /// Reward to grant once in this run.
        reward: ContentId,
    },
}

/// Situations that may be named on an authored ability check.
///
/// Tags let passive rules apply to checks with matching narrative intent
/// without relying on choice text or other UI presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AbilityCheckTag {
    /// The check is made to soothe or reduce someone's pain.
    EasePain,
    /// The check is made to help someone stay composed.
    MaintainComposure,
    /// The check is made to track a creature marked as Hunted.
    TrackHuntedCreature,
    /// The check is made to recall information about a creature marked as Hunted.
    RecallHuntedCreature,
    /// The check is made to detect Dark magic.
    DetectDarkMagic,
    /// The check is made to detect a Dark wizard.
    DetectDarkWizard,
    /// The check is made to grapple a creature.
    Grapple,
    /// The check is made to disarm a creature.
    Disarm,
}

/// Definition of a visible ability check in content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityCheckDefinition {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Optional skill that qualifies the check for proficiency-based effects.
    #[serde(default)]
    pub skill: Option<ContentId>,
    /// Narrative situations used by passive ability-check effects.
    #[serde(default)]
    pub tags: Vec<AbilityCheckTag>,
    /// Difficulty class.
    pub dc: u8,
    /// Advantage or disadvantage applied to the d20.
    #[serde(default)]
    pub mode: RollMode,
    /// Additional check modifier before the DC comparison.
    #[serde(default)]
    pub modifier: i16,
    /// Scene entered on success.
    pub success_target: Option<ContentId>,
    /// Scene entered on failure.
    pub failure_target: Option<ContentId>,
}

/// The last resolved ability check shown by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Difficulty class.
    pub dc: u8,
    /// Complete d20 dice result.
    #[serde(default)]
    pub dice: Option<DiceRoll>,
    /// Selected d20 face retained for compatibility with earlier save logs.
    pub roll: u8,
    /// Combined ability and check modifier.
    pub modifier: i8,
    /// Final check total.
    pub total: i16,
    /// Whether the check succeeded.
    pub success: bool,
}

#[cfg(test)]
mod tests {
    use super::{AbilityCheckDefinition, GameEvent};
    use crate::CombatActor;

    #[test]
    fn old_ability_check_payload_defaults_to_no_named_skill() {
        let check: AbilityCheckDefinition = ron::from_str(
            "(ability: Intelligence, dc: 12, success_target: None, failure_target: None)",
        )
        .expect("older scene checks omit the optional skill");

        assert_eq!(check.skill, None);
        assert!(check.tags.is_empty());
    }

    #[test]
    fn old_movement_events_default_to_legacy_full_turn_movement() {
        let event: GameEvent = ron::from_str(
            "CombatMoved(actor: Player, previous_distance_feet: 15, current_distance_feet: 45)",
        )
        .expect("older movement events omit their spent movement value");

        assert!(matches!(
            event,
            GameEvent::CombatMoved {
                actor: CombatActor::Player,
                movement_spent_feet: None,
                ..
            }
        ));
    }

    #[test]
    fn old_rest_event_defaults_to_no_exhaustion_and_no_provisions() {
        let event: GameEvent = ron::from_str(
            "Rested(hp: 8, resources: {}, spell_slots: {}, temporary_spell_slots: {})",
        )
        .expect("older rest events omit exhaustion and provision snapshots");

        assert!(matches!(
            event,
            GameEvent::Rested {
                previous_exhaustion_levels: None,
                exhaustion_levels: None,
                provisions,
                ..
            } if provisions.is_empty()
        ));
    }
}
