//! Expose authoritative duel and spell previews.

use super::{
    BTreeSet, CombatAction, CombatTarget, ContentId, GameEngine, SpellCastResolution,
    action_removable_conditions, active_dedications, active_sustained_action,
    active_sustaining_spell, attack_action_attack_count, bonus_action_excludes_action,
    calm_beast_feature, charm_action_available, combat_conditions, condition_has_tag,
    condition_is_removable, condition_prevents_actions, disarm_action_available, duel_attack_cover,
    duel_cover, duel_stabilization_available, duel_stand_cost, equipped_weapon_profile,
    grapple_action_available, is_prone, martial_disarm_available, martial_pin_available,
    martial_takedown_available, owned_grapple, player_casting_restrictions, player_duel_move,
    player_spell_targets, recoverable_thrown_weapon, removable_conditions,
    selected_nick_offhand_weapon, spell_target_allows_opponent, spell_target_allows_player,
    thrown_weapon_throw_available, two_weapon_offhand_profile, validate_casting_components,
    validate_metamorph_state, validate_ritual_spell_cast, versatile_two_handed_attack_allowed,
    weapon_damage_reroll_threshold, wears_nonproficient_armor, within_melee_duel_range_at_target,
    within_weapon_duel_range, within_weapon_duel_range_at_target,
};

impl GameEngine {
    /// Reports whether the active duel opponent satisfies a known spell's target policy.
    ///
    /// The result includes target permissions granted by the installed
    /// character's active features, so presentation layers can offer only
    /// targets that the authoritative command will accept.
    #[must_use]
    pub fn spell_target_allows_opponent_at_level(
        &self,
        spell_id: &crate::ContentId,
        effective_spell_level: u8,
    ) -> bool {
        self.spell_target_allows_target_at_level(
            spell_id,
            CombatTarget::Enemy,
            effective_spell_level,
        )
    }

    /// Reports whether one supported actor target satisfies a known spell's policy.
    ///
    /// Opponents are looked up by stable identity and checked against the
    /// caster's visibility restrictions. Player/self targets follow the
    /// policy's permission. The result includes permissions granted by the
    /// installed character's active features.
    #[must_use]
    pub fn spell_target_allows_target_at_level(
        &self,
        spell_id: &crate::ContentId,
        target: CombatTarget,
        effective_spell_level: u8,
    ) -> bool {
        let Some(spell) = self
            .ruleset_catalog
            .spells
            .iter()
            .find(|spell| &spell.id == spell_id)
        else {
            return false;
        };
        if target == CombatTarget::Player {
            return spell_target_allows_player(&self.state, &self.ruleset_catalog, spell);
        }
        let Some(combat) = self
            .state
            .combat
            .as_ref()
            .filter(|combat| combat.outcome.is_none())
        else {
            return false;
        };
        let opponent = match target {
            CombatTarget::Enemy => combat.setup.opponent,
            CombatTarget::AdditionalOpponent(id) => {
                if !combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == id)
                {
                    return false;
                }
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map(|opponent| opponent.targeting)
            }
            CombatTarget::Player | CombatTarget::Ally(_) => None,
        };
        spell_target_allows_opponent(
            &self.state,
            &self.ruleset_catalog,
            spell,
            target,
            opponent,
            effective_spell_level,
        )
    }

    /// Returns the player's effective targeting policy, including active range features.
    ///
    /// Returns `None` for an unknown spell or an unrepresentable range.
    #[must_use]
    pub fn player_spell_targets(&self, spell_id: &crate::ContentId) -> Option<crate::SpellTargets> {
        let spell = self
            .ruleset_catalog
            .spells
            .iter()
            .find(|spell| &spell.id == spell_id)?;
        player_spell_targets(&self.state, &self.ruleset_catalog, spell)
    }

    /// Label for the action granted by a concentration effect on the opponent.
    #[must_use]
    pub fn sustained_spell_action_title(&self) -> Option<&str> {
        let combat = self.state.combat.as_ref()?;
        active_sustained_action(combat, &self.ruleset_catalog)
            .map(|active| active.rule.title.as_str())
    }

    /// Title of an active dedicated spell that requires upkeep this turn.
    #[must_use]
    pub fn dedication_upkeep_title(&self) -> Option<&str> {
        let combat = self.state.combat.as_ref()?;
        if combat.outcome.is_some() || !combat.dedication_upkeep_due {
            return None;
        }
        let dedications = active_dedications(combat, &self.ruleset_catalog);
        let spell_id = dedications.first()?;
        self.ruleset_catalog
            .spells
            .iter()
            .find(|spell| &spell.id == spell_id)
            .map(|spell| spell.title.as_str())
    }

    /// Whether the player has a concentration or dedication effect they can release.
    #[must_use]
    pub fn can_release_concentration(&self) -> bool {
        self.state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
            && active_sustaining_spell(&self.state, &self.ruleset_catalog).is_some()
    }

    /// Destination of an available voluntary move in the active duel.
    #[must_use]
    pub fn duel_movement_destination(&self, action: CombatAction) -> Option<u16> {
        player_duel_move(&self.state, &self.ruleset_catalog, action)
            .ok()
            .map(|change| change.current)
    }

    /// Whether direct targeting of the duel opponent is blocked by cover.
    #[must_use]
    pub fn duel_opponent_has_full_cover(&self) -> bool {
        self.state
            .combat
            .as_ref()
            .is_some_and(|combat| duel_cover(combat, CombatTarget::Enemy) == crate::Cover::Full)
    }

    /// Whether the duel's generic casting actions need a specific spell selection.
    #[must_use]
    pub fn duel_has_casting_restrictions(&self) -> bool {
        let (wand, somatic) = player_casting_restrictions(&self.state, &self.ruleset_catalog);
        wand || somatic || wears_nonproficient_armor(&self.state, &self.ruleset_catalog)
    }

    /// Checks whether the caster can supply a resolved spell's required components.
    ///
    /// # Errors
    ///
    /// Returns a reason when components are unavailable or the spell is unknown.
    pub fn validate_spell_components(
        &self,
        resolution: &SpellCastResolution,
    ) -> Result<(), String> {
        validate_casting_components(&self.state, &self.ruleset_catalog, resolution)
    }

    /// Returns living opponents currently within unarmed reach, in authored order.
    #[must_use]
    pub fn duel_unarmed_strike_targets(&self) -> Vec<CombatTarget> {
        let Some(combat) = self.state.combat.as_ref().filter(|combat| {
            combat.outcome.is_none()
                && combat.pending_enemy_attack.is_none()
                && combat.pending_enemy_spell.is_none()
                && self
                    .state
                    .player_character
                    .as_ref()
                    .is_some_and(|character| character.hp > 0)
                && !condition_prevents_actions(combat, CombatTarget::Player, &self.ruleset_catalog)
        }) else {
            return Vec::new();
        };
        std::iter::once(CombatTarget::Enemy)
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
            .filter(|target| {
                let living = match target {
                    CombatTarget::Player | CombatTarget::Ally(_) => false,
                    CombatTarget::Enemy => combat.enemy_hp > 0,
                    CombatTarget::AdditionalOpponent(id) => combat
                        .additional_opponents
                        .iter()
                        .any(|opponent| opponent.id == *id && opponent.hit_points > 0),
                };
                living
                    && duel_attack_cover(combat, CombatTarget::Player, *target)
                        != crate::Cover::Full
                    && within_melee_duel_range_at_target(combat, *target)
            })
            .collect()
    }

    /// Whether a direct unarmed strike can currently reach an opponent.
    #[must_use]
    pub fn duel_unarmed_strike_available(&self) -> bool {
        !self.duel_unarmed_strike_targets().is_empty()
    }

    /// Whether an active ruleset charm action has an eligible duel target and use.
    #[must_use]
    pub fn duel_charm_action_available(&self) -> bool {
        !self.duel_opponent_has_full_cover()
            && charm_action_available(&self.state, &self.ruleset_catalog)
    }

    /// Lists living, visible hostile beasts that can be calmed with the active feature.
    #[must_use]
    pub fn duel_calm_beast_targets(&self) -> Vec<CombatTarget> {
        let Some(combat) = self.state.combat.as_ref() else {
            return Vec::new();
        };
        std::iter::once(CombatTarget::Enemy)
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
            .filter(|target| {
                duel_cover(combat, *target) != crate::Cover::Full
                    && calm_beast_feature(&self.state, &self.ruleset_catalog, *target).is_some()
            })
            .collect()
    }

    /// Whether at least one visible hostile beast can be calmed with an available feature.
    #[must_use]
    pub fn duel_calm_beast_available(&self) -> bool {
        !self.duel_calm_beast_targets().is_empty()
    }

    /// Whether the current character can write ciphers.
    #[must_use]
    pub fn can_write_ciphers(&self) -> bool {
        crate::can_write_ciphers(&self.state, &self.ruleset_catalog)
    }

    /// Lists characters available for a cipher lesson in the current scene.
    #[must_use]
    pub fn cipher_teaching_recipients(&self) -> Vec<(ContentId, String)> {
        if self
            .state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        {
            return Vec::new();
        }
        let rules = &self.social_rules.relationships;
        rules
            .actions()
            .filter(|action| action.scene == self.state.active_scene)
            .map(|action| &action.actor)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|actor| self.living_world.actor_present(&self.state, actor))
            .filter_map(|actor| {
                rules
                    .actor(actor)
                    .map(|definition| (actor.clone(), definition.name.clone()))
            })
            .collect()
    }

    /// Whether the character can currently use its transformation feature.
    #[must_use]
    pub fn metamorph_magic_available(&self) -> bool {
        validate_metamorph_state(&self.state, &self.ruleset_catalog).is_ok()
    }

    /// Whether the player can start a supported grapple in the active duel.
    #[must_use]
    pub fn duel_grapple_available(&self) -> bool {
        !self.duel_opponent_has_full_cover()
            && grapple_action_available(&self.state, &self.ruleset_catalog)
    }

    /// Whether the player can attempt the ruleset's Pin maneuver.
    #[must_use]
    pub fn duel_martial_pin_available(&self) -> bool {
        martial_pin_available(&self.state, &self.ruleset_catalog)
    }

    /// Whether the player can attempt the ruleset's Takedown maneuver.
    #[must_use]
    pub fn duel_martial_takedown_available(&self) -> bool {
        martial_takedown_available(&self.state, &self.ruleset_catalog)
    }

    /// Whether the player can attempt Disarm with the selected outcome.
    #[must_use]
    pub fn duel_martial_disarm_available(&self, object_index: u16, take: bool) -> bool {
        martial_disarm_available(
            &self.state,
            &self.ruleset_catalog,
            &self.inventory_rules,
            object_index,
            take,
        )
    }

    /// Whether the player is holding a creature they can release.
    #[must_use]
    pub fn duel_release_grapple_available(&self) -> bool {
        self.state.combat.as_ref().is_some_and(|combat| {
            combat.outcome.is_none() && owned_grapple(combat, &self.ruleset_catalog).is_some()
        })
    }

    /// Whether one opponent-held object can be selected for a disarm attempt.
    #[must_use]
    pub fn duel_disarm_available(&self, object_index: u16) -> bool {
        !self.duel_opponent_has_full_cover()
            && disarm_action_available(&self.state, &self.ruleset_catalog, object_index)
    }

    /// Whether the equipped weapon can strike the current duel opponent.
    #[must_use]
    pub fn duel_weapon_strike_available(&self) -> bool {
        !self.duel_weapon_strike_targets().is_empty()
    }

    /// Returns living opponents in reach for the equipped weapon's direct strike.
    #[must_use]
    pub fn duel_weapon_strike_targets(&self) -> Vec<CombatTarget> {
        let Some(combat) = self.state.combat.as_ref().filter(|combat| {
            combat.outcome.is_none()
                && combat.pending_enemy_attack.is_none()
                && combat.pending_enemy_spell.is_none()
                && self
                    .state
                    .player_character
                    .as_ref()
                    .is_some_and(|character| character.hp > 0)
                && !condition_prevents_actions(combat, CombatTarget::Player, &self.ruleset_catalog)
        }) else {
            return Vec::new();
        };
        let Some(profile) = equipped_weapon_profile(&self.state, &self.ruleset_catalog) else {
            return Vec::new();
        };
        std::iter::once(CombatTarget::Enemy)
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
            .filter(|target| {
                let living = match target {
                    CombatTarget::Player | CombatTarget::Ally(_) => false,
                    CombatTarget::Enemy => combat.enemy_hp > 0,
                    CombatTarget::AdditionalOpponent(id) => combat
                        .additional_opponents
                        .iter()
                        .any(|opponent| opponent.id == *id && opponent.hit_points > 0),
                };
                living
                    && duel_attack_cover(combat, CombatTarget::Player, *target)
                        != crate::Cover::Full
                    && within_weapon_duel_range_at_target(combat, profile, *target)
            })
            .collect()
    }

    /// Returns legal stable-ID targets for the pending Cleave extra attack.
    #[must_use]
    pub fn duel_cleave_attack_targets(&self) -> Vec<CombatTarget> {
        let Some(combat) = self.state.combat.as_ref().filter(|combat| {
            combat.outcome.is_none()
                && combat.pending_enemy_attack.is_none()
                && combat.pending_enemy_spell.is_none()
                && self
                    .state
                    .player_character
                    .as_ref()
                    .is_some_and(|character| character.hp > 0)
                && !condition_prevents_actions(combat, CombatTarget::Player, &self.ruleset_catalog)
        }) else {
            return Vec::new();
        };
        super::weapon_mastery_cleave::pending_cleave_targets(
            &self.state,
            combat,
            &self.ruleset_catalog,
        )
    }

    /// Whether the equipped thrown weapon can reach the current opponent.
    #[must_use]
    pub fn duel_weapon_throw_available(&self) -> bool {
        thrown_weapon_throw_available(&self.state, &self.ruleset_catalog)
    }

    /// Whether a dropped thrown weapon can be picked up at the current range.
    #[must_use]
    pub fn duel_thrown_weapon_recovery_available(&self, object_index: u16) -> bool {
        recoverable_thrown_weapon(
            &self.state,
            &self.ruleset_catalog,
            &self.inventory_rules,
            object_index,
        )
        .is_some()
    }

    /// Whether a tagged equipped weapon permits a low-damage reroll in this duel.
    #[must_use]
    pub fn duel_weapon_strike_reroll_available(&self) -> bool {
        self.duel_weapon_strike_available()
            && weapon_damage_reroll_threshold(&self.state, &self.ruleset_catalog).is_some()
    }

    /// Whether the equipped versatile weapon can be attacked with two hands.
    #[must_use]
    pub fn duel_versatile_weapon_strike_available(&self) -> bool {
        self.duel_weapon_strike_available()
            && versatile_two_handed_attack_allowed(&self.state, &self.ruleset_catalog)
    }

    /// Whether the player can spend a bonus action on a second light melee weapon.
    #[must_use]
    pub fn duel_two_weapon_fighting_available(&self) -> bool {
        self.duel_weapon_strike_available()
            && self.state.combat.as_ref().is_some_and(|combat| {
                (!combat.bonus_action_used
                    || selected_nick_offhand_weapon(&self.state, &self.ruleset_catalog).is_some())
                    && two_weapon_offhand_profile(&self.state, &self.ruleset_catalog)
                        .is_some_and(|profile| within_weapon_duel_range(combat, profile))
            })
    }

    /// Whether a selected Nick offhand can make its Light extra attack as part
    /// of the Attack action, including after the Bonus Action was spent.
    #[must_use]
    pub fn duel_nick_offhand_attack_available(&self) -> bool {
        self.duel_weapon_strike_available()
            && self
                .state
                .combat
                .as_ref()
                .zip(selected_nick_offhand_weapon(
                    &self.state,
                    &self.ruleset_catalog,
                ))
                .is_some_and(|(combat, item)| {
                    item.weapon_profile
                        .as_ref()
                        .is_some_and(|profile| within_weapon_duel_range(combat, profile))
                })
    }

    /// Returns the number of attacks in the character's supported Attack action.
    #[must_use]
    pub fn duel_attack_action_attack_count(&self) -> u8 {
        attack_action_attack_count(&self.state, &self.ruleset_catalog)
    }

    /// Movement cost of standing in the active duel, when the player can stand.
    #[must_use]
    pub fn duel_stand_cost(&self) -> Option<u16> {
        let combat = self.state.combat.as_ref()?;
        duel_stand_cost(&self.state, combat, &self.ruleset_catalog).ok()
    }

    /// Whether a used bonus action prevents the player from taking an action this turn.
    #[must_use]
    pub fn duel_bonus_action_excludes_action(&self) -> bool {
        self.state
            .combat
            .as_ref()
            .is_some_and(|combat| bonus_action_excludes_action(combat, &self.ruleset_catalog))
    }

    /// Whether the player can attempt the active ruleset's stabilization check.
    #[must_use]
    pub fn duel_stabilization_available(&self) -> bool {
        duel_stabilization_available(&self.state, &self.ruleset_catalog)
    }

    /// Returns player conditions that can be removed by spending the duel action.
    ///
    /// Conditions with a configured ability-check escape remain on their
    /// dedicated escape path. The returned order is the stable order used by
    /// `CombatAction::RemoveActionRemovableCondition` for this combat state.
    #[must_use]
    pub fn player_action_removable_conditions(&self) -> Vec<ContentId> {
        self.state.combat.as_ref().map_or_else(Vec::new, |combat| {
            action_removable_conditions(combat, &self.ruleset_catalog, CombatTarget::Player)
        })
    }

    /// Returns conditions the player can dismiss with an available bonus action.
    #[must_use]
    pub fn player_bonus_removable_conditions(&self) -> Vec<ContentId> {
        self.state.combat.as_ref().map_or_else(Vec::new, |combat| {
            if combat.bonus_action_used {
                return Vec::new();
            }
            removable_conditions(
                combat,
                &self.ruleset_catalog,
                CombatTarget::Player,
                crate::ConditionTag::BonusActionRemovable,
            )
        })
    }

    /// Returns world conditions the player can dismiss.
    ///
    /// Active duels use their combat action list instead. The returned IDs are
    /// in the same order as their instances in `WorldState`.
    #[must_use]
    pub fn world_action_removable_conditions(&self) -> Vec<ContentId> {
        if self
            .state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        {
            return Vec::new();
        }
        self.state.world.as_ref().map_or_else(Vec::new, |world| {
            world
                .timed_conditions
                .iter()
                .filter(|active| {
                    active.target == CombatTarget::Player
                        && active.rounds_remaining > 0
                        && condition_is_removable(&self.ruleset_catalog, &active.condition)
                })
                .map(|active| active.condition.clone())
                .collect()
        })
    }

    /// Returns player spell conditions with an editable appearance description.
    #[must_use]
    pub fn appearance_conditions(&self) -> Vec<(ContentId, Option<String>)> {
        self.state.appearance_conditions(&self.ruleset_catalog)
    }

    /// Returns whether the character can cast the selected spell as a ritual.
    ///
    /// Eligibility is derived from the active ruleset feature, spell metadata,
    /// known/prepared state, and the current world context.
    #[must_use]
    pub fn can_cast_ritual_spell(&self, spell: &ContentId) -> bool {
        validate_ritual_spell_cast(&self.state, &self.ruleset_catalog, &self.magic_rules, spell)
            .is_ok()
    }

    /// Returns the authored reveal spell for an unread discovered cipher.
    #[must_use]
    pub fn cipher_reveal_spell(&self, cipher: &ContentId) -> Option<&crate::SpellDefinition> {
        let found = self.state.discovered_ciphers.get(cipher)?;
        if found.access().is_some() || !found.is_valid_for(&self.ruleset_catalog) {
            return None;
        }
        let spell = found.reveal_spell()?;
        self.ruleset_catalog
            .spells
            .iter()
            .find(|entry| &entry.id == spell)
    }

    /// Whether a combatant is currently affected by a ruleset's Prone condition.
    #[must_use]
    pub fn duel_combatant_is_prone(&self, target: CombatTarget) -> bool {
        is_prone(
            combat_conditions(&self.state),
            &self.ruleset_catalog,
            target,
        )
    }

    /// Whether a named condition is configured as a physical Prone condition.
    #[must_use]
    pub fn condition_is_prone(&self, condition: &crate::ContentId) -> bool {
        condition_has_tag(&self.ruleset_catalog, condition, crate::ConditionTag::Prone)
    }
}
