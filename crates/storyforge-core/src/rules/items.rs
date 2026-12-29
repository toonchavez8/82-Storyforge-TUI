//! Typed inventory definitions and item-use effects.

use super::{
    Ability, BTreeMap, BTreeSet, ConditionTag, ContentId, Deserialize, DiceGroup, RuleFormula,
    Serialize,
};

/// Broad kind of a ruleset-defined inventory item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    /// Clothing, gear, or other carried equipment.
    Equipment,
    /// A tool, kit, or implement.
    Tool,
    /// A consumable item.
    Consumable,
    /// Currency carried as inventory entries.
    Currency,
}

/// One typed inventory item supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDefinition {
    /// Stable item identifier.
    pub id: ContentId,
    /// Character-sheet name.
    pub title: String,
    /// Broad item category used by shared systems.
    pub kind: ItemKind,
    /// Short rules or contents summary.
    #[serde(default)]
    pub description: String,
    /// Namespaced item classifications used by pack filters and inventories.
    #[serde(default)]
    pub tags: BTreeSet<ContentId>,
    /// Formula modifiers contributed while an owned instance is equipped.
    ///
    /// These are recalculated from equipped instances instead of being stored
    /// permanently on a character.
    #[serde(default)]
    pub modifiers: BTreeMap<ContentId, Vec<RuleFormula>>,
    /// Optional runtime inventory limits for systems that use stacks or
    /// unique item instances. Older packs can omit this until item play is
    /// enabled for their campaign.
    #[serde(default)]
    pub inventory: Option<crate::InventoryItemRules>,
    /// Effects of using a unique dose, keyed by its actual quality.
    #[serde(default)]
    pub use_effects: BTreeMap<crate::ItemQuality, ItemUseEffect>,
    /// Armor proficiency needed to use this equipped item without penalties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_proficiency: Option<ContentId>,
    /// Optional score and movement penalty for wearing this armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_strength_requirement: Option<ArmorStrengthRequirement>,
    /// Skill checks made with this item equipped have disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipped_skill_disadvantage: Option<ContentId>,
    /// Optional combat profile for an equipped weapon item.
    #[serde(default)]
    pub weapon_profile: Option<WeaponProfile>,
}

/// Ability score required to avoid an armor's movement penalty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorStrengthRequirement {
    /// Ability score checked while the armor is worn.
    pub ability: ContentId,
    /// Minimum score required to avoid the penalty.
    pub minimum_score: i16,
    /// Walking speed reduction in feet when the score is below the minimum.
    pub speed_penalty_feet: u16,
}

/// Pack-authored attack and damage rules for one equipped weapon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponProfile {
    /// Ability used for the attack roll and damage modifier.
    pub attack_ability: Ability,
    /// Dice rolled when the weapon hits.
    pub damage_dice: Vec<DiceGroup>,
    /// Alternate damage dice when a versatile melee weapon is attacked with
    /// two hands. `None` means the weapon has no Versatile property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versatile_damage_dice: Option<Vec<DiceGroup>>,
    /// Typed damage category used by resistances.
    pub damage_type: ContentId,
    /// Maximum authored duel distance in feet, including long range for ranged weapons.
    pub reach_feet: u16,
    /// Range used when this melee weapon is thrown, from normal to long range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrown_range: Option<ThrownWeaponRange>,
    /// Normal range for a ranged weapon. Distances above it impose Disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_range_feet: Option<u16>,
    /// Whether this weapon has the light property.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub light: bool,
    /// Whether attacking with this weapon requires both hands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub two_handed: bool,
    /// Weapon proficiency identifier that grants proficiency bonus when known.
    pub proficiency: ContentId,
    /// Whether attacks with this weapon count as magical for damage resistance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub magical: bool,
    /// Weapon mastery property that may be used by a character who selected
    /// this weapon kind through a Weapon Mastery choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastery: Option<WeaponMasteryProperty>,
}

/// Normal and long ranges for a melee weapon with the Thrown property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrownWeaponRange {
    /// Distance at which the attack has no range-based Disadvantage.
    pub normal_feet: u16,
    /// Maximum distance at which the attack can reach its target.
    pub long_feet: u16,
}

/// One mastery property printed in the 2024 SRD weapon table.
///
/// The enum records source-backed weapon metadata. Runtime support is checked
/// separately so a pack cannot imply that an unimplemented property resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaponMasteryProperty {
    /// Hit a second nearby creature after a melee hit.
    Cleave,
    /// Deal the attack ability modifier as weapon damage on a miss.
    Graze,
    /// Fold the Light property's extra attack into the Attack action.
    Nick,
    /// Push a Large-or-smaller creature up to ten feet straight away on a hit.
    Push,
    /// Impose Disadvantage on the target's next attack after a hit.
    Sap,
    /// Reduce the target's Speed after dealing weapon damage.
    Slow,
    /// Force a Constitution save to avoid Prone after a hit.
    Topple,
    /// Gain Advantage on the next attack against a creature after a hit.
    Vex,
}

impl WeaponProfile {
    /// Returns the damage dice for the grip recorded by a weapon attack.
    ///
    /// Two-handed weapons keep `damage_dice`; only versatile weapons switch to
    /// their alternate profile when the attack uses two hands.
    #[must_use]
    pub fn damage_dice_for_grip(&self, two_handed: bool) -> &[DiceGroup] {
        if two_handed {
            self.versatile_damage_dice
                .as_deref()
                .unwrap_or(&self.damage_dice)
        } else {
            &self.damage_dice
        }
    }
}

impl ItemDefinition {
    /// Returns whether the inventory profile can represent one consumable dose.
    #[must_use]
    pub fn is_single_dose(&self) -> bool {
        self.kind == ItemKind::Consumable
            && self.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none()
                    && profile.equipment_slot.is_none()
                    && !profile.quest_item
                    && !profile.requires_attunement
            })
    }
}

/// A named condition that stays on the player until the next scene entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneStatus {
    /// Stable condition identifier from the pack.
    pub id: ContentId,
    /// Display name for the character sheet and log.
    pub title: String,
}

/// What happens when the player consumes one dose of this quality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemUseEffect {
    /// Dice rolled for hit points restored.
    #[serde(default)]
    pub healing: Vec<DiceGroup>,
    /// Flat modifier added to the healing roll.
    #[serde(default)]
    pub modifier: i16,
    /// Optional condition visible until Storyforge enters another scene.
    #[serde(default)]
    pub scene_status: Option<SceneStatus>,
    /// Stabilize a downed living creature in the active duel.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stabilizes_downed_creature: bool,
    /// Remove this condition from a nearby opponent when a spell caused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes_magical_condition: Option<ContentId>,
    /// Apply a finite condition to the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_condition: Option<TimedItemCondition>,
}

/// A condition applied by an item for a fixed number of six-second rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedItemCondition {
    /// Condition supplied by the active ruleset.
    pub condition: ContentId,
    /// Duration in combat rounds, also tracked by the world clock.
    pub rounds: u16,
    /// Remove matching conditions from the user when the dose is applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removes_condition_tags: Vec<ConditionTag>,
    /// Restore removed condition snapshots when this condition expires.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub restore_removed_conditions_on_expiry: bool,
    /// Optional secondary condition representing the dose's temporary
    /// indifference effect. It ends early when the player is attacked, harmed
    /// by a spell, or a tracked encounter ally takes damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_indifference_condition: Option<ContentId>,
}

/// Combat occurrence that can end an item's temporary indifference overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimedConditionEndTrigger {
    /// The player was the target of an attack roll, whether it hit or missed.
    Attacked,
    /// A spell dealt hit-point damage to the player.
    SpellHarm,
    /// A tracked encounter ally took hit-point damage.
    WitnessedAllyHarmed,
}

impl ItemUseEffect {
    /// Checks that the dose has one supported effect.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let non_healing_effects = u8::from(self.stabilizes_downed_creature)
            + u8::from(self.removes_magical_condition.is_some())
            + u8::from(self.timed_condition.is_some());
        if non_healing_effects > 1
            || self.timed_condition.as_ref().is_some_and(|effect| {
                effect.rounds == 0
                    || (effect.restore_removed_conditions_on_expiry
                        && effect.removes_condition_tags.is_empty())
                    || effect.temporary_indifference_condition.as_ref() == Some(&effect.condition)
                    || effect
                        .removes_condition_tags
                        .iter()
                        .enumerate()
                        .any(|(index, tag)| effect.removes_condition_tags[..index].contains(tag))
            })
        {
            return false;
        }
        if non_healing_effects == 1 {
            return self.healing.is_empty() && self.modifier == 0 && self.scene_status.is_none();
        }
        let mut minimum = 0_i32;
        let mut maximum = 0_i32;
        for group in &self.healing {
            if group.count == 0 || group.sides == 0 {
                return false;
            }
            minimum += i32::from(group.count);
            maximum += i32::from(group.count) * i32::from(group.sides);
            if maximum > i32::from(i16::MAX) {
                return false;
            }
        }
        !self.healing.is_empty()
            && minimum + i32::from(self.modifier) > 0
            && maximum + i32::from(self.modifier) <= i32::from(i16::MAX)
            && self
                .scene_status
                .as_ref()
                .is_none_or(|status| !status.title.trim().is_empty())
    }
}
