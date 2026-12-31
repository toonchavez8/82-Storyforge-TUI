//! Construction, configuration, and read-only inspection methods for `GameEngine`.
//!
//! Keeping the stable public engine facade separate from command routing leaves
//! callers on the same API while the root module focuses on shared state and wiring.

use std::collections::BTreeMap;

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::{
    CombatTarget, CraftingRules, GameCommand, GameEngine, GameEvent, GameState, InventoryRules,
    LootRules, MagicRules, QuestRules, RulesetCatalog, action_surge, can_observe_duel_opponent,
    class_healing, condition_prevents_actions, configure_carrying_weights,
    duel_observation_seconds, foresight_spell, headmaster_alignment, player_has_condition_tag,
    social_charm_available, tactical_mind,
};

impl GameEngine {
    /// Available class healing features that can be used in the current duel.
    #[must_use]
    pub fn duel_class_healing_options(&self) -> Vec<(u16, &str)> {
        class_healing::options(&self.state, &self.ruleset_catalog)
    }
    /// Available Tactical Mind features for the most recent failed active check.
    #[must_use]
    pub fn tactical_mind_options(&self) -> Vec<(u16, &str)> {
        tactical_mind::options(&self.state, &self.ruleset_catalog)
    }
    /// Available Action Surge features for the current duel turn.
    #[must_use]
    pub fn action_surge_options(&self) -> Vec<(u16, &str)> {
        action_surge::options(&self.state, &self.ruleset_catalog)
    }
    /// Returns whether a visible duel opponent can be targeted with Foresight.
    #[must_use]
    pub fn can_use_spell_foresight(&self) -> bool {
        foresight_spell::available(&self.state, &self.ruleset_catalog)
    }

    /// Returns whether a spell roll for this duel target can use Foresight.
    #[must_use]
    pub fn can_use_spell_foresight_for_target(&self, target: CombatTarget) -> bool {
        foresight_spell::available_for_target(&self.state, &self.ruleset_catalog, target)
    }
    /// Creates a new game engine.
    ///
    /// # Parameters
    ///
    /// * `seed` - Seed used to initialize the random number generator.
    ///
    /// # Returns
    ///
    /// A new engine with a default game state and a deterministic RNG.
    #[must_use]
    pub fn new(state: GameState, seed: u64) -> Self {
        Self::new_with_inventory_rules(state, seed, InventoryRules::default())
    }

    /// Returns the alignment of a character currently under Headmaster control.
    #[must_use]
    pub fn headmaster_alignment(&self) -> Option<&str> {
        headmaster_alignment(&self.state, &self.ruleset_catalog)
    }

    /// Dispatches terminal input as a Headmaster decision during transformation.
    /// Navigation remains available without recording a gameplay decision.
    pub fn dispatch_interactive(&mut self, command: GameCommand) -> Vec<GameEvent> {
        let command = if self.headmaster_alignment().is_some()
            && !matches!(
                command,
                GameCommand::SelectNextChoice { .. }
                    | GameCommand::SelectPreviousChoice { .. }
                    | GameCommand::HeadmasterAction(_)
            ) {
            GameCommand::HeadmasterAction(Box::new(command))
        } else {
            command
        };
        self.dispatch(command)
    }

    /// Creates a game engine with inventory rules from a validated content pack.
    #[must_use]
    pub fn new_with_inventory_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
    ) -> Self {
        Self::new_with_ruleset(state, seed, inventory_rules, RulesetCatalog::default())
    }

    /// Creates an engine using the inventory rules and catalog from a validated ruleset.
    #[must_use]
    pub fn new_with_ruleset(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
    ) -> Self {
        Self::new_with_loot_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            LootRules::default(),
        )
    }

    /// Creates an engine with all validated campaign gameplay rules.
    #[must_use]
    pub fn new_with_loot_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
    ) -> Self {
        Self::new_with_magic_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            MagicRules::default(),
        )
    }

    /// Creates an engine with explicit fallback spellcasting rules.
    ///
    /// A class-specific policy from `ruleset_catalog` takes precedence when
    /// the installed character has one. Preparation availability comes from
    /// the current world location. Ordinary magic commands keep learning
    /// closed; the root level-up command opens a temporary learning context
    /// while it validates and applies the class progression step.
    #[must_use]
    pub fn new_with_magic_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
        magic_rules: MagicRules,
    ) -> Self {
        Self::new_with_crafting_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            magic_rules,
            CraftingRules::default(),
        )
    }

    /// Creates an engine with validated campaign crafting rules.
    #[must_use]
    pub fn new_with_crafting_rules(
        mut state: GameState,
        seed: u64,
        mut inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
        magic_rules: MagicRules,
        crafting_rules: CraftingRules,
    ) -> Self {
        if state.scene_history.is_empty() {
            state.scene_history.push(state.active_scene.clone());
        }
        let seed = if state.rng_seed == 0 {
            state.rng_seed = seed;
            seed
        } else {
            state.rng_seed
        };
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        for _ in 0..state.rng_counter {
            let _ = rng.next_u32();
        }
        configure_carrying_weights(&mut inventory_rules, &state, &ruleset_catalog);
        Self {
            state,
            rng,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            magic_rules,
            crafting_rules,
            quest_rules: QuestRules::default(),
            social_rules: crate::SocialRules::default(),
            campaign_rules: crate::CampaignRules::default(),
            shop_locations: None,
            living_world: crate::simulation::LivingWorldDefinition::default(),
        }
    }

    /// Installs quest definitions used by root quest commands.
    #[must_use]
    pub fn with_quest_rules(mut self, quest_rules: QuestRules) -> Self {
        self.quest_rules = quest_rules;
        self
    }

    /// Installs the campaign's validated living-world definitions.
    #[must_use]
    pub fn with_living_world(
        mut self,
        definitions: crate::simulation::LivingWorldDefinition,
    ) -> Self {
        self.social_rules.companion_world.set_world(&definitions);
        self.living_world = definitions;
        self
    }

    /// Installs the campaign's validated relationship definitions.
    #[must_use]
    pub fn with_relationship_rules(mut self, rules: crate::RelationshipRules) -> Self {
        self.social_rules.relationships = rules;
        self
    }

    /// Installs the campaign's validated NPC and faction rules.
    #[must_use]
    pub fn with_social_rules(mut self, mut rules: crate::SocialRules) -> Self {
        rules.factions.initialize(&mut self.state);
        rules.companion_world.set_world(&self.living_world);
        self.social_rules = rules;
        self
    }

    /// Installs validated arc rules and initializes progress for a new game.
    #[must_use]
    pub fn with_campaign_rules(mut self, rules: crate::CampaignRules) -> Self {
        rules.initialize(&mut self.state);
        self.campaign_rules = rules;
        self
    }

    /// Returns the active campaign progression rules.
    #[must_use]
    pub fn campaign_rules(&self) -> &crate::CampaignRules {
        &self.campaign_rules
    }

    /// Returns the active campaign's social rules.
    #[must_use]
    pub fn social_rules(&self) -> &crate::SocialRules {
        &self.social_rules
    }

    /// Returns the active campaign's relationship definitions.
    #[must_use]
    pub fn relationship_rules(&self) -> &crate::RelationshipRules {
        &self.social_rules.relationships
    }

    /// Lists present campaign actors that can currently be targeted by Veela Charm.
    #[must_use]
    pub fn veela_charm_options(&self) -> Vec<(crate::ContentId, String)> {
        self.social_rules
            .relationships
            .veela_charm_targets()
            .filter(|target| {
                social_charm_available(
                    &self.state,
                    &self.ruleset_catalog,
                    &self.social_rules.relationships,
                    Some(&self.living_world),
                    &target.actor,
                )
            })
            .filter_map(|target| {
                let actor = self.social_rules.relationships.actor(&target.actor)?;
                Some((target.actor.clone(), actor.name.clone()))
            })
            .collect()
    }

    /// Returns the broad attitudes of present campaign actors when a feature reveals them.
    #[must_use]
    pub fn visible_auras(&self) -> Vec<crate::VisibleAura> {
        if !self.can_sense_attitudes()
            || self.state.combat.is_some()
            || self
                .state
                .world
                .as_ref()
                .is_some_and(|world| world.journey.is_some())
        {
            return Vec::new();
        }
        self.social_rules
            .relationships
            .visible_auras(&self.state, &self.living_world)
    }

    fn can_sense_attitudes(&self) -> bool {
        self.state.character.as_ref().is_some_and(|character| {
            self.ruleset_catalog.features.iter().any(|feature| {
                character.features.contains(&feature.id)
                    && feature
                        .effects
                        .contains(&crate::AtomicEffect::SenseIntelligentAttitudes)
            })
        })
    }

    /// Returns the visible intelligent opponent's aura during an active duel.
    #[must_use]
    pub fn visible_duel_aura(&self) -> Option<crate::AuraDisposition> {
        let combat = self.state.combat.as_ref()?;
        let opponent = combat.setup.opponent?;
        if !self.can_sense_attitudes()
            || combat.outcome.is_some()
            || combat.enemy_hp <= 0
            || self.state.player_character.as_ref()?.hp <= 0
            || !opponent.visible
            || player_has_condition_tag(combat, &self.ruleset_catalog, crate::ConditionTag::Blinded)
            || combat.area_blocks_sight_between(CombatTarget::Player, CombatTarget::Enemy)
        {
            return None;
        }
        if (opponent.kind == crate::DuelCreatureKind::Humanoid || combat.setup.enemy_aura.is_some())
            && combat.conditions.iter().any(|active| {
                active.target == CombatTarget::Enemy
                    && active.rounds_remaining > 0
                    && self.ruleset_catalog.conditions.iter().any(|definition| {
                        definition.id == active.condition
                            && definition.prevents_hostile_actions
                            && definition.tags.contains(&crate::ConditionTag::UntilHarmed)
                    })
            })
        {
            return Some(crate::AuraDisposition::Neutral);
        }
        combat.setup.enemy_aura.or_else(|| {
            (opponent.kind == crate::DuelCreatureKind::Humanoid).then_some(if opponent.hostile {
                crate::AuraDisposition::Hostile
            } else {
                crate::AuraDisposition::Neutral
            })
        })
    }

    /// Returns consecutive observation time and the required time in seconds.
    /// Observation starts when a visible duel opponent is present.
    #[must_use]
    pub fn duel_observation_progress(&self) -> Option<(u16, u16)> {
        let combat = self.state.combat.as_ref()?;
        let required = duel_observation_seconds(&self.state, &self.ruleset_catalog)?;
        let elapsed = combat.observed_rounds.saturating_mul(6).min(required);
        Some((elapsed, required))
    }

    /// Reports whether the player can spend an action to sense the opponent's hit points.
    #[must_use]
    pub fn duel_hit_point_sensing_available(&self) -> bool {
        let Some(combat) = self.state.combat.as_ref() else {
            return false;
        };
        self.duel_observation_progress()
            .is_some_and(|(elapsed, required)| elapsed >= required)
            && can_observe_duel_opponent(&self.state, &self.ruleset_catalog)
            && !condition_prevents_actions(combat, CombatTarget::Player, &self.ruleset_catalog)
    }

    /// Returns the inventory rules used to validate item transfers.
    #[must_use]
    pub const fn inventory_rules(&self) -> &InventoryRules {
        &self.inventory_rules
    }

    /// Restricts root shop transactions to the campaign-authored world locations.
    ///
    /// The location map is runtime content configuration, not saved gameplay
    /// state. Event replay must receive the same map through
    /// [`crate::apply_events_with_crafting_rules_and_shop_locations`].
    #[must_use]
    pub fn with_shop_locations(
        mut self,
        locations: BTreeMap<crate::ContentId, crate::ContentId>,
    ) -> Self {
        self.shop_locations = Some(locations);
        self
    }

    /// Returns an immutable reference to the current game state.
    ///
    /// Callers can inspect the state without being able to modify it directly.
    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }
}
