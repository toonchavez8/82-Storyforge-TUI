//! Typed spell effects and their scaling.

use super::{ConditionTag, ContentId, Deserialize, DiceGroup, PullMode, Serialize};

const fn default_ability_modifier_multiplier() -> u8 {
    1
}

/// One cantrip improvement available at a character-level threshold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CantripScale {
    /// Minimum character level for the additional effects.
    pub character_level: u8,
    /// Additional effects applied at and above this threshold.
    pub additional_effects: Vec<SpellEffect>,
}

/// Additional spell effects unlocked by using a slot of the listed level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellUpcastStep {
    /// Minimum slot level for the additional effects.
    pub slot_level: u8,
    /// Additional effects applied at and above this slot level.
    pub additional_effects: Vec<SpellEffect>,
}

/// Additional independent spell attacks unlocked by a higher slot level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellAttackUpcastStep {
    /// Minimum slot level that grants the additional attacks.
    pub slot_level: u8,
    /// Additional ranged spell attacks added at this level and above.
    pub additional_attacks: u8,
}

/// Damage scheduled for the affected creature's next turn end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDelayedDamage {
    /// Dice rolled when the damage trigger resolves.
    pub dice: Vec<DiceGroup>,
    /// One die of this size added for each slot level above the spell's base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_die_per_slot: Option<u8>,
    /// Damage type supplied by the active ruleset.
    pub damage_type: ContentId,
}

/// When a saving throw can end an active combat condition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionSaveTiming {
    /// At the end of the affected creature's turn.
    #[default]
    EndOfTurn,
    /// At the start of the affected creature's turn.
    StartOfTurn,
    /// By spending the affected creature's action during its turn.
    SpendAction,
}

/// Override a condition's duration when it is applied to a creature kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellConditionDurationOverride {
    /// Creature kind that uses this duration instead of the base duration.
    pub target_kind: crate::DuelCreatureKind,
    /// Duration in combat rounds for the matching creature kind.
    pub rounds: u16,
}

/// A typed effect that can be resolved by an exploration or combat action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellEffect {
    /// Roll damage against the selected target.
    Damage {
        /// Dice rolled for the damage.
        dice: Vec<DiceGroup>,
        /// Damage type supplied by the active ruleset.
        damage_type: ContentId,
        /// Double this effect's damage against a magically resistant opponent.
        #[serde(default)]
        double_damage_to_magic_resistance: bool,
    },
    /// Roll damage and add a multiple of the caster's spellcasting modifier.
    CastingAbilityDamage {
        /// Dice rolled for the damage.
        dice: Vec<DiceGroup>,
        /// Damage type supplied by the active ruleset.
        damage_type: ContentId,
        /// Multiplier applied to the caster's spellcasting modifier.
        #[serde(default = "default_ability_modifier_multiplier")]
        ability_modifier_multiplier: u8,
        /// Double this effect's damage against a magically resistant opponent.
        #[serde(default)]
        double_damage_to_magic_resistance: bool,
    },
    /// Make a ranged spell attack and apply separate effects for hits and misses.
    RangedSpellAttack {
        /// Effects applied to the selected target after a successful hit.
        on_hit: Vec<SpellEffect>,
        /// Damage effects applied when the attack misses.
        ///
        /// Miss effects are intentionally limited to damage so their result
        /// cannot introduce a condition or state change after a failed attack.
        #[serde(default)]
        on_miss: Vec<SpellEffect>,
        /// Whether damage in `on_miss` is halved, rounded down.
        #[serde(default)]
        half_damage_on_miss: bool,
        /// Whether matching upcast damage is folded into the branch's base roll.
        ///
        /// This keeps damage that is defined as one scaled pool in one roll,
        /// which matters when resistance or half damage rounds the result.
        #[serde(default)]
        merge_upcast_damage_with_base: bool,
        /// Additional on-hit effects unlocked at character-level thresholds.
        #[serde(default)]
        on_hit_cantrip_scaling: Vec<CantripScale>,
        /// Effects added to `on_hit` when this attack's spell is upcast.
        #[serde(default)]
        on_hit_upcast: Vec<SpellUpcastStep>,
        /// Effects added to `on_miss` when this attack's spell is upcast.
        #[serde(default)]
        on_miss_upcast: Vec<SpellUpcastStep>,
        /// Extra independent attacks granted by higher spell slots.
        #[serde(default)]
        additional_attacks_upcast: Vec<SpellAttackUpcastStep>,
    },
    /// Ask the target to save against the caster's spell save DC.
    ///
    /// The selected branch is applied atomically. When configured, damage
    /// effects in the success branch deal half their rolled total, rounded
    /// down. One save may follow a successful ranged spell attack, but saves do
    /// not nest inside save outcomes.
    SavingThrow {
        /// Ability ID used by the target's saving throw.
        ability: ContentId,
        /// Effects applied when the target meets or exceeds the save DC.
        on_success: Vec<SpellEffect>,
        /// Effects applied when the target rolls below the save DC.
        on_failure: Vec<SpellEffect>,
        /// Whether damage effects in `on_success` are halved.
        #[serde(default)]
        half_damage_on_success: bool,
        /// Effects added to both save outcomes when cast with a higher slot.
        ///
        /// Added damage stays within the selected save branch, so success
        /// handling such as half damage still applies to it.
        #[serde(default)]
        upcast: Vec<SpellUpcastStep>,
    },
    /// Attempt to interrupt a pending opponent spell.
    ///
    /// A verbal spell at or below the chosen slot level is interrupted
    /// automatically. A higher-level verbal spell requires the caster's
    /// spellcasting ability check against the configured base plus the
    /// incoming spell level. The condition is applied after interruption, or
    /// after a nonverbal spell resolves, for the configured number of rounds.
    InterruptHostileSpell {
        /// Base added to the incoming spell's level for a counter check DC.
        ability_check_dc_base: u8,
        /// Condition imposed on the spellcaster after a successful response.
        condition: ContentId,
        /// Full-round duration of the condition after the interrupted action.
        rounds: u16,
    },
    /// Apply one shared damage roll and a separate saving throw to each
    /// combatant inside a duel-centered sphere.
    ///
    /// Current duel geometry only represents the player and one opponent.
    /// This effect requires an active duel and can center on a combatant or a
    /// selected point along the duel axis.
    Area {
        /// Base radius of the sphere in feet.
        radius_feet: u16,
        /// Radius added per spell-slot level above the base spell level.
        #[serde(default)]
        radius_feet_per_slot_above: u16,
        /// Feet a non-center creature is pushed away after failing its save.
        #[serde(default)]
        push_non_center_on_failure_feet: Option<u16>,
        /// The single saving throw and matching damage effect applied in area.
        effects: Vec<SpellEffect>,
    },
    /// Create a persistent area centered on a selected point along the duel axis.
    ///
    /// Unlike [`SpellEffect::Area`], this effect does not resolve saves or
    /// damage when cast. The area remains in combat state until its duration
    /// expires or its required concentration ends.
    CreateCombatArea {
        /// Spatial behavior supplied by the active ruleset.
        kind: crate::CombatAreaKind,
        /// Base radius of the area in feet.
        radius_feet: u16,
        /// Radius added for each slot level above the spell's base level.
        #[serde(default)]
        radius_feet_per_slot_above: u16,
        /// Maximum duration in combat rounds.
        duration_rounds: u16,
        /// Wind speed in miles per hour that disperses the area, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        disperses_at_wind_speed_mph: Option<u16>,
        /// Maximum distance from the caster for the selected point.
        range_feet: u16,
        /// Permit the selected area center to be an unattended duel object.
        ///
        /// Only objects whose position projects onto the duel's one-dimensional
        /// axis can be selected. An opaque covering blocks the effect.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        allow_unattended_object_target: bool,
        /// Dispel spell-created light at or below this source level when its
        /// emitting combatant is inside the new area.
        ///
        /// The duel tracks light-emitting conditions on combatants, not light
        /// attached to separate carried or unattended objects.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dispel_light_up_to_spell_level: Option<u8>,
        /// Highest spell level blocked by this barrier at its base casting.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocks_spell_levels_through: Option<u8>,
        /// Additional spell levels blocked per slot above the spell's base.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocks_spell_levels_per_slot_above_base: Option<u8>,
    },
    /// Roll one shared hit-point budget through a caster-originating duel area
    /// and paralyze creatures from nearest to farthest while the budget permits.
    ///
    /// The current duel model reduces the area to its player-opponent line.
    /// It cannot represent objects, extra creatures, or the cube's other
    /// spatial dimensions.
    HitPointBudgetAreaCondition {
        /// Maximum duel distance from the caster included in the area.
        radius_feet: u16,
        /// Whether the caster is also a creature in the affected area.
        #[serde(default)]
        include_caster: bool,
        /// Base hit-point budget dice.
        dice: Vec<DiceGroup>,
        /// Additional dice rolled for each slot above the spell's base level.
        #[serde(default)]
        dice_per_slot_above_base: Option<DiceGroup>,
        /// Condition applied to each creature covered by the remaining budget.
        condition: ContentId,
        /// Base duration in combat rounds.
        rounds: u16,
        /// Additional rounds added for each two slot levels above base.
        #[serde(default)]
        rounds_per_two_slots_above_base: u16,
    },
    /// Restore hit points to the selected target.
    Healing {
        /// Dice rolled for the healing.
        dice: Vec<DiceGroup>,
    },
    /// Stabilize a living combatant who has 0 hit points.
    Stabilize,
    /// Restore hit points from base dice and a scaled spellcasting modifier.
    CastingAbilityHealing {
        /// Base dice or, in a cast resolution, the complete dice expression.
        dice: Vec<DiceGroup>,
        /// One die of this size per level above the spell's base level.
        #[serde(default)]
        extra_die_per_slot: Option<u8>,
        /// Multiplier applied to the caster's spellcasting ability modifier.
        #[serde(default = "default_ability_modifier_multiplier")]
        ability_modifier_multiplier: u8,
        /// Reject targets above this percentage of their hit point maximum.
        #[serde(default)]
        target_hp_at_most_percent: Option<u8>,
    },
    /// Apply a named condition for a number of combat rounds.
    ApplyCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
        /// Duration in rounds.
        rounds: u16,
        /// Ability save that can end this condition.
        #[serde(default)]
        ends_on_save: Option<ContentId>,
        /// When the save that can end this condition is made.
        #[serde(default)]
        save_timing: ConditionSaveTiming,
        /// Optional damage applied at the end of the target's next turn.
        ///
        /// This trigger requires a one-round duration so it resolves only
        /// once, at the end of the target's next duel turn.
        #[serde(default)]
        damage_at_target_turn_end: Option<SpellDelayedDamage>,
        /// Optional condition durations selected by the target's creature kind.
        #[serde(default)]
        target_duration_overrides: Vec<SpellConditionDurationOverride>,
    },
    /// Apply one condition when the selected target is at or below an HP threshold, or another when it is above.
    ///
    /// Both branches must be [`SpellEffect::ApplyCondition`]. The HP snapshot
    /// and selected branch are recorded in the cast event so replay cannot
    /// silently choose a different outcome after other effects change HP.
    ConditionalConditionByTargetHitPoints {
        /// Highest current target HP that selects `at_or_below`.
        target_hit_points_at_most: u16,
        /// Condition applied when current target HP is at or below the threshold.
        at_or_below: Box<SpellEffect>,
        /// Condition applied when current target HP exceeds the threshold.
        above: Box<SpellEffect>,
    },
    /// Select one typed spell effect using the target's current hit points.
    ///
    /// The selected branch and HP snapshot are recorded for deterministic
    /// event replay. This broader branch supports effects such as Power Word
    /// Kill, where the result is a defeat or damage rather than a condition.
    ConditionalByTargetHitPoints {
        /// Highest current target HP that selects `at_or_below`.
        target_hit_points_at_most: u16,
        /// Effect applied when current target HP is at or below the threshold.
        at_or_below: Box<SpellEffect>,
        /// Effect applied when current target HP exceeds the threshold.
        above: Box<SpellEffect>,
    },
    /// Reduce a supported duel opponent to zero HP as a spell effect.
    ///
    /// The current campaign death model can resolve this for the primary duel
    /// opponent. It rejects other targets until their permanent death states
    /// are represented by the game state.
    KillTarget,
    /// Apply a save-ended condition that temporarily imposes exhaustion.
    ///
    /// The target's prior level is retained so the temporary effect can end
    /// without removing exhaustion gained while the condition was active.
    ApplyTemporaryExhaustionCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
        /// Duration in combat rounds.
        rounds: u16,
        /// Ability save that can end this condition.
        ends_on_save: ContentId,
        /// When the save that can end this condition is made.
        #[serde(default)]
        save_timing: ConditionSaveTiming,
        /// Exhaustion level imposed at the spell's base slot level.
        levels: u8,
        /// Exhaustion levels imposed at selected higher slot levels.
        #[serde(default)]
        upcast: Vec<TemporaryExhaustionUpcast>,
    },
    /// Apply a condition only when a failed saving throw misses its DC by at
    /// least the configured margin.
    ApplyConditionOnSaveFailureBy {
        /// Minimum amount by which the failed save must miss its DC.
        minimum_failure_by: u8,
        /// Condition effect to apply when the save misses by that margin.
        effect: Box<SpellEffect>,
    },
    /// Add exhaustion levels to the duel opponent, up to a ruleset cap.
    ///
    /// Character exhaustion requires persistent character-state support and is
    /// not represented by this duel-scoped effect.
    AddExhaustion {
        /// Number of levels added by the effect.
        levels: u8,
        /// Maximum exhaustion level this effect can reach.
        maximum: u8,
    },
    /// Remove a named condition from the selected target.
    RemoveCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
    },
    /// Remove one selected condition from the target's active duel conditions.
    RemoveOneCondition {
        /// Conditions the caster may select for removal, in display order.
        conditions: Vec<ContentId>,
        /// Require the cure spell's effective level to meet the active
        /// condition's recorded source spell level when that level exists.
        ///
        /// The default preserves Resistant Spell semantics in older cast
        /// snapshots that predate this field.
        #[serde(default = "default_source_level_cure_gate")]
        must_meet_source_spell_level: bool,
    },
    /// End one active spell effect on the target, using its recorded source level.
    DispelSpell {
        /// A cast at this slot level or higher automatically ends an eligible spell.
        automatic_spell_level: u8,
        /// Transfiguration spells cannot be ended by this dispel effect.
        excludes_transfiguration: bool,
        /// When set, only active spells from this school can be ended.
        #[serde(default)]
        required_school: Option<String>,
        /// Active character feature that guarantees success on a higher-level spell.
        #[serde(default)]
        automatic_success_feature: Option<ContentId>,
    },
    /// End each ongoing spell on the target, checking separately for spells
    /// above the effective level of this cast.
    DispelAllSpells,
    /// Remove every active spell effect whose target condition carries this tag.
    DispelSpellsByConditionTag {
        /// Typed condition tag identifying the defensive effects to end.
        tag: ConditionTag,
    },
    /// Remove active areas sourced by spells with this ruleset tag.
    DispelCombatAreasBySpellTag {
        /// Source spell classification used to select an area.
        tag: super::SpellTag,
    },
    /// Increase the separation between the characters in a one-opponent duel.
    Knockback {
        /// Base distance pushed away from the caster.
        base_feet: u16,
        /// Additional feet per point of the caster's spellcasting modifier.
        casting_modifier_multiplier: u8,
        /// Additional feet for each effective spell level above the base spell level.
        #[serde(default)]
        feet_per_spell_level_above_base: u16,
        /// Permit the caster to select an opponent-held object instead of the creature.
        ///
        /// Older content keeps the original creature-only target behavior.
        #[serde(default)]
        allow_held_object_target: bool,
        /// Require a Strength contest using this caster modifier for a creature
        /// or carried-object target.
        #[serde(default)]
        contest_strength_modifier: Option<i8>,
    },
    /// Pull the caster and selected creature toward one another.
    PullTogether {
        /// Distance each combatant moves at the spell's base level.
        base_feet_per_actor: u16,
        /// Additional distance each combatant moves per slot above base.
        feet_per_slot_above_base: u16,
        /// Whether the target resisted and only the caster is pulled.
        #[serde(default)]
        mode: PullMode,
    },
    /// Drop one object held by the duel opponent.
    DropHeldObject {
        /// Distance the object lands from its holder at the spell's base level.
        base_distance_feet: u16,
        /// Additional drop distance per slot level above the spell's base level.
        #[serde(default)]
        distance_feet_per_slot_above_base: u16,
    },
    /// Make one selected opponent-held object grant its holder Advantage
    /// against nonmagical Disarm attempts for a duel-local duration.
    ProtectHeldObjectAgainstDisarm {
        /// Duration in duel rounds.
        rounds: u16,
    },
    /// Restore a named character resource by an exact amount.
    RestoreResource {
        /// Resource supplied by the active ruleset.
        resource: ContentId,
        /// Amount restored.
        amount: u16,
    },
    /// Change a story flag through the existing scene-effect model.
    SceneFlag {
        /// Story flag key.
        key: String,
        /// Value to set or add.
        value: i32,
        /// Whether `value` is added to the existing flag.
        add: bool,
    },
    /// Show that a direction-finding spell points the caster's wand north.
    PointWandNorth,
    /// Reveal the recent non-Prior-Incantato spell history of the caster's wand.
    PriorIncantato,
}

/// Exhaustion level imposed by a temporary-exhaustion spell at one slot level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryExhaustionUpcast {
    /// Minimum effective spell slot level for this value.
    pub slot_level: u8,
    /// Exhaustion level imposed at this slot level.
    pub levels: u8,
}

const fn default_source_level_cure_gate() -> bool {
    true
}

impl SpellEffect {
    /// Whether resolving this effect needs a selected actor.
    #[must_use]
    pub const fn requires_target(&self) -> bool {
        !matches!(
            self,
            Self::SceneFlag { .. } | Self::PointWandNorth | Self::PriorIncantato
        )
    }
}
