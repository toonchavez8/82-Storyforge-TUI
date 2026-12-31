//! Runtime duel state and saved reaction or effect records.

use serde::{Deserialize, Serialize};

use super::{
    AdditionalOpponentState, BattlefieldActor, BattlefieldDefinition, BattlefieldState, CombatArea,
    CombatAreaKind, CombatLifeState, CombatOutcome, CombatTarget, DroppedDuelObject, DuelAllyState,
    DuelHostileSpellAction, DuelSetup, HeldDuelObject,
};
use crate::{ContentId, SpellDelayedDamage};

/// The point reached in a Fighter's Action Surge turn.
///
/// Action Surge uses the existing duel turn boundary: the normal action runs
/// first, then the extra-action window remains open until a non-Magic action
/// resolves or the player ends the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionSurgePhase {
    /// The action that normally ends the player's turn is still available.
    MainActionRequired,
    /// The normal action resolved and the Action Surge action is available.
    AdditionalActionReady,
}

/// Runtime state for an active or just-completed duel.
#[expect(
    clippy::struct_excessive_bools,
    reason = "combat resource flags are independent and may be used together in a turn"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    /// Counter prepared for a later spell reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepared_counter: Option<ContentId>,
    /// Saved positions for an encounter that uses fixed cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battlefield: Option<BattlefieldState>,
    /// Content setup that defines the encounter.
    pub setup: DuelSetup,
    /// Objects still held by the opponent during this duel.
    #[serde(default)]
    pub enemy_held_objects: Vec<HeldDuelObject>,
    /// Independent saved hit points and life states for added opponents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_opponents: Vec<AdditionalOpponentState>,
    /// Current hit points for allies authored in the battlefield definition.
    ///
    /// Older combat snapshots have no ally state, and their embedded battlefield
    /// definitions have no allies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allies: Vec<DuelAllyState>,
    /// Objects dropped by duel participants and still on the ground.
    #[serde(default)]
    pub dropped_objects: Vec<DroppedDuelObject>,
    /// Current enemy hit points.
    pub enemy_hp: i32,
    /// Saved life state for the player. Missing values in older saves are
    /// inferred from the player's current hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_life_state: Option<CombatLifeState>,
    /// Saved life state for the opponent. Missing values in older saves are
    /// inferred from the opponent's current hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_life_state: Option<CombatLifeState>,
    /// Current round number, beginning at one.
    pub round: u32,
    /// Active Action Surge step, when the Fighter has opened an extra-action turn.
    ///
    /// Missing values in earlier combat saves mean no Action Surge is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_surge_phase: Option<ActionSurgePhase>,
    /// Round in which Action Surge was used, enforcing one use per turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_surge_used_round: Option<u32>,
    /// Last round in which direct sunlight damaged the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sunlight_damage_round: Option<u32>,
    /// Last round in which the player spent Foresight in this duel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foresight_used_round: Option<u32>,
    /// Consecutive complete rounds spent observing the opponent.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub observed_rounds: u16,
    /// Incoming attack waiting for the player to use or decline a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_enemy_attack: Option<PendingEnemyAttack>,
    /// Visible added opponent's attack waiting for a pre-roll Foresight choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_additional_opponent_foresight: Option<PendingAdditionalOpponentForesight>,
    /// Added opponent's condition save waiting for a pre-roll Foresight choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_additional_opponent_condition_foresight:
        Option<PendingAdditionalOpponentConditionForesight>,
    /// Added opponent whose latest movement is still resolving condition effects.
    ///
    /// Event replay uses this cursor between the serialized move, triggered
    /// saves, and a possible Foresight pause. It clears when movement effects
    /// complete so an older move cannot authorize a later save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_condition_opponent: Option<crate::OpponentId>,
    /// Enemy attack waiting for the player to use the Protection Fighting Style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_protection_attack: Option<PendingProtectionAttack>,
    /// Incoming spell waiting for the player to use or decline a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_enemy_spell: Option<Box<PendingEnemySpell>>,
    /// An action spell awaiting completion on the player's next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_delayed_spell: Option<Box<PendingDelayedSpell>>,
    /// An enemy action spell awaiting its next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_hostile_delayed_spell: Option<Box<PendingHostileDelayedSpell>>,
    /// Magical conditions the player may resist before the enemy turn ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_condition_resistance: Option<PendingConditionResistance>,
    /// Magical hazard conditions awaiting the player's reaction choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_hazard_resistances: Vec<PendingHazardResistance>,
    /// Whether the player has spent their reaction in the current round.
    #[serde(default)]
    pub player_reaction_used: bool,
    /// Whether the one-use item remains available.
    pub item_available: bool,
    /// Conditions applied to a combatant and their remaining round duration.
    #[serde(default)]
    pub conditions: Vec<CombatCondition>,
    /// Condition ID for the active Vex benefit, when one was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vex_condition: Option<ContentId>,
    /// Opponent a player-side Vex benefit applies to.
    ///
    /// Older saves omit this value; an active legacy Vex condition defaults to
    /// the primary opponent when its attack mode is evaluated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vex_target: Option<CombatTarget>,
    /// Persistent spatial effects such as fog areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<CombatArea>,
    /// Exhaustion levels currently recorded for the duel opponent.
    #[serde(default)]
    pub enemy_exhaustion_levels: u8,
    /// Temporary exhaustion effect currently imposed on the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_exhaustion: Option<TemporaryExhaustionState>,
    /// Whether the player has used a bonus action in the current round.
    #[serde(default)]
    pub bonus_action_used: bool,
    /// An unarmed hit is awaiting the player's optional bonus-action grapple.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending_martial_grapple: bool,
    /// A Light-weapon Attack action is waiting for the optional offhand attack.
    ///
    /// This is distinct from `bonus_action_used` because declining the attack
    /// leaves the Bonus Action unspent while the turn ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending_offhand_attack: bool,
    /// A successful Cleave hit is waiting for a stable-ID target choice.
    ///
    /// The source target, equipped weapon, and equipment slot are retained so
    /// replay and save resume can verify the same weapon and adjacency window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_cleave_attack: Option<PendingCleaveAttack>,
    /// Turn number in which the player's Cleave extra attack was used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleave_used_round: Option<u32>,
    /// Whether the next spell cast with an action must be a cantrip.
    #[serde(default)]
    pub bonus_spell_limits_action: bool,
    /// Whether the player's movement budget was fully spent this turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub player_movement_used: bool,
    /// Movement already spent this turn, including any cost to stand or crawl.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub player_movement_spent_feet: u16,
    /// Additional movement granted by the current turn's Tactical Shift use.
    ///
    /// The pool is separate from ordinary speed so using Second Wind after
    /// moving can still grant its full half-speed allowance. It resets when
    /// the combat turn advances; older saves default to no additional movement.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tactical_shift_movement_remaining_feet: u16,
    /// Whether an active dedicated spell must be maintained with this turn's action.
    ///
    /// Older saves default to due so a previously active dedication is never
    /// silently treated as maintained after loading.
    #[serde(default = "legacy_dedication_upkeep_due")]
    pub dedication_upkeep_due: bool,
    /// Terminal outcome, when the duel has ended.
    pub outcome: Option<CombatOutcome>,
}

/// An enemy attack paused before damage while the player can respond.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEnemyAttack {
    /// The original attack roll, retained so a reaction never rerolls it.
    pub roll: crate::DiceRoll,
    /// Armor class used for the initial hit determination.
    pub target_ac: u8,
    /// Known or prepared reaction spells with a currently available slot.
    pub available_spells: Vec<ContentId>,
    /// Stable identity when an additional opponent owns the paused attack.
    /// Missing values retain the legacy primary opponent behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacker_opponent: Option<crate::OpponentId>,
}

/// An added opponent's attack paused before its d20 so Foresight can replace it.
///
/// Capturing the attack facts before prompting ties the chosen result to this
/// attack after a save and resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAdditionalOpponentForesight {
    /// Stable identity of the opponent making the attack.
    pub attacker: crate::OpponentId,
    /// Attack bonus after encounter-authored modifiers.
    pub attack_modifier: i16,
    /// Advantage state captured before the player chooses.
    pub attack_mode: crate::RollMode,
    /// Armor Class captured before the player chooses.
    pub target_ac: u8,
}

/// An added opponent's condition save paused before its d20 for Foresight.
///
/// The cursor and roll inputs let the response resume at the same condition
/// without repeating earlier conditions or movement after loading a save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAdditionalOpponentConditionForesight {
    /// Stable identity of the opponent whose response is paused.
    pub attacker: crate::OpponentId,
    /// Condition whose start, action, or end-of-turn save is pending.
    pub condition: ContentId,
    /// Position in the active condition list when the save was offered.
    pub condition_index: usize,
    /// Ability used by the saving throw.
    pub ability: ContentId,
    /// Saved DC used by the current condition save.
    pub dc: u8,
    /// Scheduled save phase; movement-triggered saves use the trigger snapshot below.
    pub timing: crate::ConditionSaveTiming,
    /// Snapshot of a movement trigger, present only for movement-triggered saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_trigger: Option<crate::ConditionMovementTrigger>,
    /// Save modifier after any recorded saving-throw penalty.
    pub modifier: i16,
    /// Advantage state captured before the choice.
    pub mode: crate::RollMode,
    /// Whether the target automatically fails this saving throw.
    pub auto_failed: bool,
    /// Penalty condition consumed by this save, if one applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_condition: Option<ContentId>,
    /// Penalty roll already made before the prompt, if one applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_roll: Option<Box<crate::DiceRoll>>,
}

/// An enemy attack paused before rolling while the player considers Protection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingProtectionAttack {
    /// Ally selected by the encounter as the attack's target.
    pub target: CombatTarget,
    /// Attacker's bonus after active penalties.
    pub attack_modifier: i16,
    /// Attack mode before Protection imposes disadvantage.
    pub attack_mode: crate::RollMode,
    /// Target Armor Class captured when the reaction window opened.
    pub target_ac: u8,
}

/// An enemy spell paused while the character may use a spell reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEnemySpell {
    /// Encounter-authored spell, cast facts, and original affected combatants.
    pub action: DuelHostileSpellAction,
    /// Successful component save already resolved before this reaction window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
}

/// A spell whose resources were spent while its effects were delayed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDelayedSpell {
    /// Original selections and validated spellcasting events. Effects are still unresolved.
    pub cast: crate::TargetedSpellCast,
    /// The only round in which the player can complete this spell.
    pub ready_on_round: u32,
}

/// An encounter spell whose casting check delayed its effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingHostileDelayedSpell {
    /// The encounter's authored spell action.
    pub action: DuelHostileSpellAction,
    /// The round in which the enemy can complete the action.
    pub ready_on_round: u32,
}

/// Conditions from one hostile spell that a long-rest feature can resist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingConditionResistance {
    /// Spell that applied the conditions.
    pub source_spell: ContentId,
    /// Once-per-long-rest resource consumed by resisting a condition.
    pub resource: ContentId,
    /// Newly applied conditions available for the player to choose from.
    pub conditions: Vec<ContentId>,
}

/// A magical hazard condition the player may resist as a reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingHazardResistance {
    /// Encounter hazard that imposed the condition.
    pub hazard: ContentId,
    /// Condition to remove if the reaction is used.
    pub condition: ContentId,
    /// Long-rest resource spent by the reaction.
    pub resource: ContentId,
}

/// A target's save to complete a verbal spell while a condition disrupts speech.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellcastingSave {
    /// Active condition that required the save.
    pub condition: ContentId,
    /// Ability used for the save.
    pub ability: crate::Ability,
    /// Result of the target's d20 save.
    pub roll: crate::DiceRoll,
    /// DC captured when the disrupting condition was applied.
    pub dc: u8,
    /// One-time saving-throw penalty condition consumed by this save, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_condition: Option<ContentId>,
    /// Roll for the one-time penalty, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_roll: Option<crate::DiceRoll>,
    /// Whether the target met the DC without being forced to fail.
    pub success: bool,
}

/// Replayable effect applications produced by an encounter-authored enemy cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellCast {
    /// Encounter spell action whose cast plan was resolved.
    pub action: DuelHostileSpellAction,
    /// Save already resolved for any active verbal-spell disruption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
    /// Applications in the same order as the expanded spell effect plan.
    pub applications: Vec<crate::SpellEffectApplication>,
    /// Conditions eligible for the player's post-cast resistance reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition_resistance: Option<PendingConditionResistance>,
}

/// A hostile spell redirected by the player's Spell Deflection reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellDeflection {
    /// Encounter spell and original affected-combatant facts.
    pub action: DuelHostileSpellAction,
    /// Save already resolved before this reaction window was offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
    /// Sorcery Point resource consumed by the reaction.
    pub resource: ContentId,
    /// Sorcery Point pool before the reaction.
    pub previous_points: crate::CharacterResource,
    /// Sorcery Point pool after the reaction.
    pub current_points: crate::CharacterResource,
    /// Creature selected to receive the redirected spell effect, if any.
    pub redirect_target: Option<CombatTarget>,
    /// Ordered effect applications produced by the deflection.
    pub applications: Vec<crate::SpellEffectApplication>,
}

const fn legacy_dedication_upkeep_due() -> bool {
    true
}

// Serde's `skip_serializing_if` requires a predicate that borrows the field.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u16) -> bool {
    *value == 0
}

/// One active, ruleset-named condition on a combatant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatCondition {
    /// Optional player description for a condition that permits appearance edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance_description: Option<String>,
    /// Combatant affected by the condition.
    pub target: CombatTarget,
    /// Condition identifier supplied by the ruleset.
    pub condition: ContentId,
    /// Spell that created this condition, when it came from a spell cast.
    #[serde(default)]
    pub source_spell: Option<ContentId>,
    /// Effective slot level of the spell that created this condition.
    #[serde(default)]
    pub source_spell_level: Option<u8>,
    /// Actual slot level used for concentration when the effective source
    /// level would change whether the spell requires concentration. `None`
    /// preserves the legacy source-level fallback and covers casts where both
    /// levels produce the same concentration result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration_slot_level: Option<u8>,
    /// Remaining duration in combat rounds.
    pub rounds_remaining: u16,
    /// Ability save that can end this condition.
    #[serde(default)]
    pub ends_on_save: Option<ContentId>,
    /// Turn timing for the save that can end this condition.
    #[serde(default)]
    pub save_timing: crate::ConditionSaveTiming,
    /// Save or action-escape DC captured when the condition was applied.
    #[serde(default)]
    pub save_dc: Option<u8>,
    /// One-time damage that resolves at the affected creature's next turn end.
    #[serde(default)]
    pub pending_damage: Option<PendingCombatDamage>,
    /// Original cast values for actions granted by this condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustained_cast: Option<SustainedCast>,
}

/// Baseline and imposed exhaustion levels for one temporary condition effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryExhaustionState {
    /// Condition that owns this temporary exhaustion effect.
    pub condition: ContentId,
    /// Exhaustion level recorded before this condition imposed its effect.
    pub baseline_levels: u8,
    /// Exhaustion level imposed while this condition remains active.
    pub imposed_levels: u8,
}

/// Values carried from the original spell cast into later turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SustainedCast {
    /// Effective level for damage scaling, independent of dispel resistance.
    pub level: u8,
    /// Caster's spell save DC when the effect was applied.
    pub dc: u8,
}

/// A typed damage trigger stored on an active combat condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCombatDamage {
    /// Damage rule recorded by the spell effect.
    pub damage: SpellDelayedDamage,
    /// Whether the target's successful initial save halves this damage.
    pub half_damage: bool,
}

/// Constitution save prompted by damage while sustaining a spell in a duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcentrationSave {
    /// Spell being sustained when damage is applied.
    pub spell: ContentId,
    /// Constitution saving throw, including any proficiency and roll mode.
    pub roll: crate::DiceRoll,
    /// Higher of ten or half the damage taken, rounded down.
    pub dc: i32,
    /// Whether concentration survived the damage.
    pub success: bool,
}

impl CombatState {
    /// Returns the player-relative axis position for an authored unattended
    /// object in the one-opponent duel.
    ///
    /// The model has no north/south coordinate. Objects at the opponent's feet
    /// and objects directly away from the player have an unambiguous position.
    #[must_use]
    pub fn unattended_object_position_feet(&self, object_id: &crate::ContentId) -> Option<i32> {
        let opponent_distance = self.setup.opponent?.distance_feet;
        let object = self
            .dropped_objects
            .iter()
            .find(|object| object.object.id == *object_id)?;
        let offset = match object.direction {
            crate::DuelObjectDirection::AtFeet => 0,
            crate::DuelObjectDirection::AwayFromPlayer => {
                i32::from(object.distance_from_enemy_feet)
            }
            crate::DuelObjectDirection::North
            | crate::DuelObjectDirection::NorthEast
            | crate::DuelObjectDirection::East
            | crate::DuelObjectDirection::SouthEast
            | crate::DuelObjectDirection::South
            | crate::DuelObjectDirection::SouthWest
            | crate::DuelObjectDirection::West
            | crate::DuelObjectDirection::NorthWest => return None,
        };
        Some(i32::from(opponent_distance).saturating_add(offset))
    }

    /// Returns the authored target for the primary opponent's basic attack.
    ///
    /// A configured ally target remains stable across saves, then falls back
    /// to the player after that ally reaches 0 hit points.
    #[must_use]
    pub fn enemy_attack_target(&self) -> CombatTarget {
        self.setup
            .battlefield
            .as_ref()
            .and_then(|field| field.enemy_attack_target)
            .filter(|id| {
                self.allies
                    .iter()
                    .any(|ally| ally.id == *id && ally.hit_points > 0)
            })
            .map_or(CombatTarget::Player, CombatTarget::Ally)
    }

    /// Creates runtime state from content-authored duel setup.
    #[must_use]
    pub fn from_setup(setup: DuelSetup) -> Self {
        let enemy_held_objects = setup.enemy_held_objects.clone();
        let dropped_objects = setup.initial_dropped_objects.clone();
        let additional_opponents = setup
            .additional_opponents
            .iter()
            .map(AdditionalOpponentState::from_definition)
            .collect();
        let allies = setup
            .battlefield
            .as_ref()
            .into_iter()
            .flat_map(|battlefield| &battlefield.allies)
            .map(DuelAllyState::from_definition)
            .collect();
        let battlefield = setup.opponent.and_then(|opponent| {
            if setup.battlefield.is_none() && setup.additional_opponents.is_empty() {
                return None;
            }
            let mut battlefield = setup.battlefield.as_ref().map_or_else(
                || BattlefieldState::new(&BattlefieldDefinition::default(), opponent.distance_feet),
                |definition| BattlefieldState::new(definition, opponent.distance_feet),
            );
            for additional in &setup.additional_opponents {
                battlefield.positions.insert(
                    BattlefieldActor::AdditionalOpponent(additional.id),
                    additional.position_feet,
                );
            }
            Some(battlefield)
        });
        Self {
            prepared_counter: None,
            battlefield,
            enemy_held_objects,
            dropped_objects,
            additional_opponents,
            allies,
            enemy_hp: setup.enemy_hp,
            player_life_state: Some(CombatLifeState::Conscious),
            enemy_life_state: Some(CombatLifeState::Conscious),
            setup,
            round: 1,
            action_surge_phase: None,
            action_surge_used_round: None,
            last_sunlight_damage_round: None,
            foresight_used_round: None,
            observed_rounds: 0,
            pending_enemy_attack: None,
            pending_additional_opponent_foresight: None,
            pending_additional_opponent_condition_foresight: None,
            movement_condition_opponent: None,
            pending_protection_attack: None,
            pending_enemy_spell: None,
            pending_delayed_spell: None,
            pending_hostile_delayed_spell: None,
            pending_condition_resistance: None,
            pending_hazard_resistances: Vec::new(),
            player_reaction_used: false,
            item_available: true,
            conditions: Vec::new(),
            vex_condition: None,
            vex_target: None,
            areas: Vec::new(),
            enemy_exhaustion_levels: 0,
            temporary_exhaustion: None,
            bonus_action_used: false,
            pending_martial_grapple: false,
            pending_offhand_attack: false,
            pending_cleave_attack: None,
            cleave_used_round: None,
            bonus_spell_limits_action: false,
            player_movement_used: false,
            player_movement_spent_feet: 0,
            tactical_shift_movement_remaining_feet: 0,
            dedication_upkeep_due: false,
            outcome: None,
        }
    }

    /// Returns the saved life state, or infers it for a save made before life
    /// states were recorded.
    #[must_use]
    pub fn life_state(&self, target: CombatTarget, player_hp: i32) -> CombatLifeState {
        let (saved_state, hit_points) = match target {
            CombatTarget::Player => (self.player_life_state, player_hp),
            CombatTarget::Enemy => (self.enemy_life_state, self.enemy_hp),
            CombatTarget::AdditionalOpponent(id) => {
                return self
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map_or(CombatLifeState::Downed, |opponent| {
                        opponent.effective_life_state()
                    });
            }
            CombatTarget::Ally(id) => {
                return self
                    .allies
                    .iter()
                    .find(|ally| ally.id == id)
                    .map_or(CombatLifeState::Downed, DuelAllyState::effective_life_state);
            }
        };
        match (hit_points > 0, saved_state) {
            (true, _) => CombatLifeState::Conscious,
            (false, Some(CombatLifeState::Stable)) => CombatLifeState::Stable,
            (false, _) => CombatLifeState::Downed,
        }
    }

    /// Updates the saved life state for one duel participant.
    pub fn set_life_state(&mut self, target: CombatTarget, life_state: CombatLifeState) {
        match target {
            CombatTarget::Player => self.player_life_state = Some(life_state),
            CombatTarget::Enemy => self.enemy_life_state = Some(life_state),
            CombatTarget::AdditionalOpponent(id) => {
                if let Some(opponent) = self
                    .additional_opponents
                    .iter_mut()
                    .find(|opponent| opponent.id == id)
                {
                    opponent.life_state = Some(life_state);
                }
            }
            CombatTarget::Ally(id) => {
                if let Some(ally) = self.allies.iter_mut().find(|ally| ally.id == id) {
                    ally.life_state = Some(life_state);
                }
            }
        }
    }

    /// Returns the current position for a combatant on the encounter axis.
    ///
    /// Saved battlefield positions take precedence so a resumed encounter does
    /// not fall back to its authored starting position after movement.
    pub(crate) fn combatant_position_feet(&self, target: CombatTarget) -> Option<i32> {
        match target {
            CombatTarget::Player => self
                .battlefield
                .as_ref()
                .and_then(|field| field.positions.get(&BattlefieldActor::Player))
                .copied()
                .or(Some(0)),
            CombatTarget::Enemy => self
                .battlefield
                .as_ref()
                .and_then(|field| field.positions.get(&BattlefieldActor::Opponent))
                .copied()
                .or_else(|| {
                    self.setup
                        .opponent
                        .map(|opponent| i32::from(opponent.distance_feet))
                }),
            CombatTarget::AdditionalOpponent(id) => self
                .battlefield
                .as_ref()
                .and_then(|field| {
                    field
                        .positions
                        .get(&BattlefieldActor::AdditionalOpponent(id))
                })
                .copied()
                .or_else(|| {
                    self.setup
                        .additional_opponents
                        .iter()
                        .find(|opponent| opponent.id == id)
                        .map(|opponent| opponent.position_feet)
                }),
            CombatTarget::Ally(id) => self
                .battlefield
                .as_ref()
                .and_then(|field| field.positions.get(&BattlefieldActor::Ally(id)))
                .copied()
                .or_else(|| {
                    self.setup
                        .battlefield
                        .as_ref()?
                        .allies
                        .iter()
                        .find(|ally| ally.id == id)
                        .map(|ally| ally.position_feet)
                }),
        }
    }

    /// Reports whether terrain or an area blocks sight between battlefield actors.
    pub(crate) fn actor_sight_blocked(
        &self,
        from: &BattlefieldActor,
        to: &BattlefieldActor,
    ) -> bool {
        if self
            .zone_visibility(from, to)
            .is_some_and(|(visible, _)| !visible)
        {
            return true;
        }
        let (player, opponent, source, target) = if let Some(field) = &self.battlefield {
            let position = |actor| field.positions.get(actor).copied();
            let (Some(player), Some(opponent), Some(source), Some(target)) = (
                position(&BattlefieldActor::Player),
                position(&BattlefieldActor::Opponent),
                position(from),
                position(to),
            ) else {
                return true;
            };
            (player, opponent, source, target)
        } else {
            let Some(opponent) = self.setup.opponent else {
                return true;
            };
            let position = |actor: &BattlefieldActor| match actor {
                BattlefieldActor::Player | BattlefieldActor::Companion(_) => Some(0),
                BattlefieldActor::Opponent => Some(i32::from(opponent.distance_feet)),
                BattlefieldActor::AdditionalOpponent(_)
                | BattlefieldActor::Ally(_)
                | BattlefieldActor::Other(_) => None,
            };
            let (Some(source), Some(target)) = (position(from), position(to)) else {
                return true;
            };
            (0, i32::from(opponent.distance_feet), source, target)
        };
        // Area coordinates follow the player toward the opponent on the fixed axis.
        let direction = if opponent < player { -1 } else { 1 };
        let relative = |position: i32| position.saturating_sub(player).saturating_mul(direction);
        self.areas.iter().any(|area| {
            area.kind == CombatAreaKind::HeavyObscurement
                && area.intersects_sight_segment(relative(source), relative(target))
        })
    }

    /// Reports whether an active heavy-obscurement area intersects sight
    /// between two combatants in this duel.
    #[must_use]
    pub fn area_blocks_sight_between(&self, from: CombatTarget, to: CombatTarget) -> bool {
        if self
            .zone_visibility(&from.into(), &to.into())
            .is_some_and(|(visible, _)| !visible)
        {
            return true;
        }
        let (Some(from_position), Some(to_position)) = (
            self.combatant_position_feet(from),
            self.combatant_position_feet(to),
        ) else {
            return false;
        };
        self.areas.iter().any(|area| {
            area.kind == CombatAreaKind::HeavyObscurement
                && area.intersects_sight_segment(from_position, to_position)
        })
    }

    /// Whether an active area barrier blocks an effect from an outside source.
    pub(crate) fn barrier_blocks_effect_from(
        &self,
        source: CombatTarget,
        target: CombatTarget,
        spell_level: Option<u8>,
    ) -> bool {
        let (Some(source_position), Some(target_position)) = (
            self.combatant_position_feet(source),
            self.combatant_position_feet(target),
        ) else {
            return false;
        };
        self.areas.iter().any(|area| {
            area.blocks_effect_from_outside(source_position, target_position, spell_level)
        })
    }
}

/// A saved Cleave choice tied to the weapon and target that triggered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCleaveAttack {
    /// Opponent hit by the weapon attack that offered Cleave.
    pub source_target: CombatTarget,
    /// Selected weapon whose mastery created the extra attack.
    pub weapon: ContentId,
    /// Equipment slot holding the selected weapon at the triggering hit.
    pub slot: crate::EquipmentSlot,
}
