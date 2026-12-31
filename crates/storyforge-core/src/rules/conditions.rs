//! Condition definitions, tags, and rule modifiers.

use super::{Ability, ContentId, Deserialize, RollMode, Serialize, SpellDelayedDamage};

/// Combat behavior for a named condition supplied by the active ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDefinition {
    /// Stable condition identifier.
    pub id: ContentId,
    /// Display name used by the combat panel.
    pub title: String,
    /// Player-facing rules summary.
    pub description: String,
    /// Whether the affected opponent skips its combat response.
    #[serde(default)]
    pub prevents_actions: bool,
    /// Whether a hostile target skips its combat response while affected.
    ///
    /// This is useful for a charmed duel opponent: the current one-opponent
    /// model has no alternate targets or social actions to resolve.
    #[serde(default)]
    pub prevents_hostile_actions: bool,
    /// Whether damage from the player ends this condition in a duel.
    #[serde(default)]
    pub ends_when_harmed_by_player: bool,
    /// Roll mode granted to attacks made against the affected combatant.
    #[serde(default)]
    pub attack_rolls_against: Option<RollMode>,
    /// Roll mode applied to attacks made by the affected combatant.
    #[serde(default)]
    pub attack_rolls_by: Option<RollMode>,
    /// Ability saves the affected combatant automatically fails while this
    /// condition is active.
    #[serde(default)]
    pub auto_fail_saves: Vec<ContentId>,
    /// Ability saves the affected combatant rolls with Disadvantage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disadvantage_on_saves: Vec<ContentId>,
    /// Damage outcome used when the affected combatant succeeds or fails one
    /// of the configured saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saving_throw_damage_adjustment: Option<SavingThrowDamageAdjustment>,
    /// Typed categories represented by this condition.
    #[serde(default)]
    pub tags: Vec<ConditionTag>,
    /// Saving-throw categories against which this condition grants Advantage.
    #[serde(default)]
    pub saving_throw_advantage_against: Vec<ConditionTag>,
    /// Caster action and opponent escape rule while this spell condition lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustained_action: Option<SustainedAction>,
    /// Ability check the affected creature may spend its action to make to end
    /// this condition against the original caster's spell save DC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_escape_ability: Option<ContentId>,
    /// Voluntary movement-speed effect imposed by this condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_restriction: Option<MovementRestriction>,
    /// Signed armor class modifier from this active condition. Distinct
    /// conditions stack; a repeated condition on one target refreshes its
    /// existing instance. The alias keeps older content packs readable.
    #[serde(
        default,
        alias = "armor_class_bonus",
        skip_serializing_if = "Option::is_none"
    )]
    pub armor_class_modifier: Option<i8>,
    /// Signed saving throw modifiers keyed by ability ID.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub saving_throw_modifiers: std::collections::BTreeMap<ContentId, i8>,
    /// Saving throw and effects triggered whenever this creature moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_trigger: Option<ConditionMovementTrigger>,
    /// Player action available to stabilize a downed combatant while this
    /// condition remains active on that target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stabilization_check: Option<StabilizationCheck>,
}

/// A typed skill check that can stabilize a target bearing a combat condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StabilizationCheck {
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for proficiency and skill-specific modifiers.
    pub skill: ContentId,
    /// Difficulty class for the check.
    pub dc: u8,
    /// Roll mode granted by the target's active condition.
    #[serde(default)]
    pub mode: RollMode,
    /// Hit points restored to the target when the check succeeds.
    pub hit_points_on_success: u8,
}

/// A damage type resisted while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageResistance {
    /// Condition that grants the resistance while active on a combatant.
    pub condition: ContentId,
    /// Damage type reduced by this condition.
    pub damage_type: ContentId,
    /// Restrict this resistance to damage from nonmagical sources.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nonmagical_only: bool,
}

/// A damage type prevented while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageImmunity {
    /// Condition that grants immunity while active on a combatant.
    pub condition: ContentId,
    /// Damage type prevented by this condition.
    pub damage_type: ContentId,
    /// Restrict this immunity to damage from one spell. `None` applies it to
    /// every source of the configured damage type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<ContentId>,
}

/// An item condition removes a matching condition from the drinker.
/// Active antidotes also block matching future item doses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemConditionAntidote {
    /// Condition granted by the antidote.
    pub antidote: ContentId,
    /// Condition removed from the drinker by the antidote.
    pub countered: ContentId,
}

/// A damage type that is doubled while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageVulnerability {
    /// Condition that grants the vulnerability while active on a combatant.
    pub condition: ContentId,
    /// Damage type doubled by this condition.
    pub damage_type: ContentId,
}

/// Advantage on a particular skill check while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSkillCheckAdvantage {
    /// Condition granting the advantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for the check.
    pub skill: ContentId,
}

/// An extra die on a specific ability and skill check while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSkillCheckBonus {
    /// Condition granting the bonus.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for the check.
    pub skill: ContentId,
    /// Number of sides on the bonus die.
    pub die_sides: u8,
}

/// Disadvantage on a particular skill check while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSkillCheckDisadvantage {
    /// Condition imposing the disadvantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for the check.
    pub skill: ContentId,
}

/// Advantage on checks using an ability while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionAbilityCheckAdvantage {
    /// Condition granting the advantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
}

/// Disadvantage on checks using an ability while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionAbilityCheckDisadvantage {
    /// Condition imposing the disadvantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
}

/// Advantage against a condition tag, except when the applied condition has another tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSavingThrowAdvantageExcept {
    /// Condition granting the advantage.
    pub condition: ContentId,
    /// Tag on the condition the saving throw would prevent.
    pub condition_tag: ConditionTag,
    /// Tag that excludes the saving throw from this advantage.
    pub excluded_tag: ConditionTag,
}

/// A minimum effective ability score granted while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionAbilityScoreFloor {
    /// Condition granting the minimum.
    pub condition: ContentId,
    /// Ability whose effective score is raised.
    pub ability: ContentId,
    /// Minimum score while the condition remains active.
    pub minimum: u8,
}

/// Typed save and failure effects for movement under an active condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionMovementTrigger {
    /// Ability used for the save triggered by movement.
    pub ability: ContentId,
    /// Condition applied when the movement save fails.
    pub condition_on_failure: ContentId,
    /// Duration of the failure condition in duel rounds.
    pub condition_rounds: u16,
    /// Damage dealt when the movement save fails.
    pub damage_on_failure: SpellDelayedDamage,
}

/// A condition's damage outcome override for selected saving throw abilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingThrowDamageAdjustment {
    /// Ability saves that use these outcome overrides.
    pub abilities: Vec<ContentId>,
    /// Damage outcome when the target succeeds on one of the configured saves.
    pub on_success: SaveDamageOutcome,
    /// Damage outcome when the target fails one of the configured saves.
    pub on_failure: SaveDamageOutcome,
}

/// Damage taken after a saving throw resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaveDamageOutcome {
    /// Apply the spell's ordinary damage for this save result.
    Full,
    /// Apply half of the rolled damage, rounding down.
    Half,
    /// Apply none of the rolled damage.
    Prevented,
}

/// How an active condition changes the creature's voluntary movement speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovementRestriction {
    /// Halve speed, rounding down.
    Halved,
    /// Reduce speed to zero, including bonuses.
    Stopped,
    /// Reduce speed by this many feet. Multiple reductions use the largest value.
    ReducedBy(u16),
    /// Increase speed by this many feet while the condition is active.
    IncreasedBy(u16),
}

/// A damage action granted by a sustained spell condition in a duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SustainedAction {
    /// Player-facing action label.
    pub title: String,
    /// Save against damage. Success halves the result.
    pub save_ability: ContentId,
    /// Dice at the spell's base level.
    pub dice: crate::DiceGroup,
    /// Extra dice of this size for each effective level above the base.
    #[serde(default)]
    pub extra_die_per_level: Option<u8>,
    /// Type of the resulting damage.
    pub damage_type: ContentId,
    /// Ability check the affected opponent can spend its action to make.
    pub escape_ability: ContentId,
}

/// A ruleset-independent category used to connect condition-specific effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionTag {
    /// Allow the player to describe the appearance changed by this condition.
    DescribableAppearance,
    /// A drastic change can be recognized through an observer's Investigation action.
    InspectableDisguise,
    /// Remove the condition after the affected creature makes an attack roll.
    DisadvantageOnNextAttack,
    /// Grant Advantage on the affected creature's next attack roll.
    AdvantageOnNextAttack,
    /// The affected creature has Advantage on all saving throws.
    AdvantageOnSavingThrows,
    /// The affected creature cannot use a wand to cast spells.
    WandUnavailable,
    /// The affected creature cannot perform somatic components.
    SomaticUnavailable,
    /// The affected creature cannot see visible targets.
    Blinded,
    /// The affected creature cannot hear sounds.
    Deafened,
    /// The condition represents becoming frightened.
    Frightened,
    /// The condition represents being charmed.
    Charmed,
    /// The affected creature is immune to effects that apply a Charmed condition.
    ImmuneToCharmed,
    /// The frightened condition was caused by a Dementor.
    DementorFear,
    /// An active spell condition that represents defensive magic.
    DefensiveMagic,
    /// An active condition that stops low-level ranged spell attacks.
    LowLevelSpellAttackWard,
    /// Physical posture that persists until the creature stands up.
    Prone,
    /// The condition represents a creature held in a grapple.
    Grappled,
    /// Grappling uses the 2014 opposed ability-check procedure in a duel.
    GrappleContest,
    /// A Pin condition linked to the player's active grapple.
    GrapplePin,
    /// The condition persists until removed and is not shortened by round advancement.
    UntilDispelled,
    /// A form changed by instantaneous magic persists until explicitly restored.
    PersistentForm,
    /// A condition that persists until the affected creature is harmed or receives a condition.
    UntilHarmed,
    /// The creature spends its movement dancing in place without changing position.
    DancingInPlace,
    /// The affected creature can end this condition by spending its action.
    ///
    /// Action-removable conditions can be ended by spending an action.
    ActionRemovable,
    /// The affected creature can end this condition with a bonus action.
    BonusActionRemovable,
    /// Light emitted in a cone, with a further dim-light extension.
    EmitsLight {
        /// Length of the bright cone in feet.
        bright_cone_feet: u16,
        /// Additional length of dim light in feet.
        dim_extension_feet: u16,
    },
    /// Light emitted in a radius, with a further ring of dim light.
    EmitsLightRadius {
        /// Radius of bright light in feet.
        bright_radius_feet: u16,
        /// Additional radius of dim light in feet.
        dim_extension_feet: u16,
    },
    /// An exposed flame that area effects such as Aguamenti can extinguish.
    ExposedFlame,
    /// The affected creature can breathe underwater while this condition lasts.
    BreathesUnderwater,
    /// The affected creature can breathe in a vacuum while this condition lasts.
    BreathesInVacuum,
    /// On the creature's next saving throw, subtract a roll of this die once.
    SavingThrowPenaltyDie {
        /// Number of sides on the die subtracted from the next saving throw.
        sides: u8,
    },
    /// The creature must save with this ability to cast a verbal spell.
    VerbalSpellSave {
        /// Ability used for the save against verbal spellcasting.
        ability: crate::Ability,
    },
    /// The affected creature cannot take reactions while this condition lasts.
    PreventsReactions,
    /// The affected creature can use an action or a bonus action on its turn.
    ActionOrBonusAction,
    /// The affected creature can make at most one melee or ranged attack on its turn.
    SingleAttackPerTurn,
    /// Delay an action spell when the casting d20 reaches this value.
    DelayActionSpell {
        /// Inclusive minimum roll that delays the spell, from 1 to 20.
        minimum_roll: u8,
    },
}
