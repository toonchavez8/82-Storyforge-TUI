//! Expose rest, companion, and investigation previews.

use super::{
    ContentId, DiceRoll, GameEngine, companion_combat, foresight_pool_size, heroic_inspiration,
    long_rest_cantrip, long_rest_mastery, rest_with_preparation, short_rest_hit_dice,
    short_rest_slot_recovery, short_rest_spell_exchange, travel_segment_minutes,
};

impl GameEngine {
    /// Checks a proposed prepared spell list and long rest without changing state.
    ///
    /// # Errors
    ///
    /// Returns the same rejection reason as dispatch if either the rest or the
    /// spell list is invalid.
    pub fn preview_long_rest_preparation(&self, spells: &[crate::ContentId]) -> Result<(), String> {
        rest_with_preparation(
            &self.state,
            &self.ruleset_catalog,
            &self.inventory_rules,
            &self.magic_rules,
            spells,
        )
        .map(|_| ())
    }

    /// Lists legal class-cantrip exchanges for the active character.
    #[must_use]
    pub fn long_rest_cantrip_exchanges(&self) -> Vec<crate::LongRestCantripExchange> {
        long_rest_cantrip::options(&self.state, &self.ruleset_catalog)
    }

    /// Lists legal exchanges for mastered spells after a long rest.
    #[must_use]
    pub fn long_rest_mastery_exchanges(&self) -> Vec<crate::LongRestMasteryExchange> {
        long_rest_mastery::options(&self.state, &self.ruleset_catalog)
    }

    /// Checks a long rest with a mastery exchange without changing state.
    ///
    /// # Errors
    /// Returns the rejection reason for an unavailable exchange or preparation.
    pub fn preview_long_rest_mastery_exchange(
        &self,
        spells: Option<&[ContentId]>,
        exchange: &crate::LongRestMasteryExchange,
        cantrip: Option<&crate::LongRestCantripExchange>,
    ) -> Result<(), String> {
        long_rest_mastery::resolve(
            &self.state,
            &self.ruleset_catalog,
            &self.inventory_rules,
            &self.magic_rules,
            spells,
            exchange,
            cantrip,
        )
        .map(|_| ())
    }

    /// Checks a long rest with a cantrip exchange without changing state.
    ///
    /// # Errors
    /// Returns the rejection reason when the rest or exchange is unavailable.
    pub fn preview_long_rest_cantrip_exchange(
        &self,
        spells: Option<&[ContentId]>,
        exchange: &crate::LongRestCantripExchange,
    ) -> Result<(), String> {
        long_rest_cantrip::resolve(
            &self.state,
            &self.ruleset_catalog,
            &self.inventory_rules,
            &self.magic_rules,
            spells,
            exchange,
        )
        .map(|_| ())
    }

    /// Lists the expended slots an active short-rest recovery feature can restore.
    #[must_use]
    pub fn short_rest_slot_recovery_options(&self) -> Option<crate::ShortRestSlotRecoveryOptions> {
        short_rest_slot_recovery::options(&self.state, &self.ruleset_catalog)
    }

    /// Returns the duration of one route segment with pace and terrain applied.
    #[must_use]
    pub fn travel_segment_minutes(
        &self,
        pace: crate::TravelPace,
        regional_percent: u16,
        difficult_terrain: bool,
    ) -> u16 {
        travel_segment_minutes(
            &self.state,
            &self.ruleset_catalog,
            pace,
            regional_percent,
            difficult_terrain,
        )
    }

    /// Lists Hit Dice available to heal during a short rest.
    #[must_use]
    pub fn short_rest_hit_dice_options(&self) -> Option<crate::ShortRestHitDiceOptions> {
        short_rest_hit_dice::options(&self.state, &self.ruleset_catalog)
    }

    /// Available Hit Dice grouped by size, in class selection order.
    #[must_use]
    pub fn short_rest_hit_dice_choices(&self) -> Vec<crate::ShortRestHitDiceOptions> {
        short_rest_hit_dice::choices(&self.state, &self.ruleset_catalog)
    }

    /// Lists the prepared-spell exchanges available at the end of a short rest.
    #[must_use]
    pub fn short_rest_spell_exchanges(&self) -> Vec<crate::ShortRestSpellExchange> {
        short_rest_spell_exchange::options(&self.state, &self.ruleset_catalog)
    }

    /// Returns the current suggested duel action for a companion.
    ///
    /// # Errors
    /// Returns the reason no action can currently be proposed.
    pub fn companion_proposal(
        &self,
        actor: &ContentId,
    ) -> Result<crate::CompanionProposal, String> {
        companion_combat::proposal(
            &self.state,
            &self.social_rules.companions,
            &self.ruleset_catalog,
            &self.inventory_rules,
            actor,
        )
    }

    /// Lists the legal direct actions for a companion in the current duel.
    ///
    /// # Errors
    /// Returns the reason no action is available.
    pub fn companion_actions(
        &self,
        actor: &ContentId,
    ) -> Result<Vec<crate::CompanionAction>, String> {
        companion_combat::available(
            &self.state,
            &self.social_rules.companions,
            &self.ruleset_catalog,
            &self.inventory_rules,
            actor,
        )
    }

    /// Reports whether a visible companion can use a stored Foresight result.
    #[must_use]
    pub fn can_use_companion_foresight(&self, actor: &ContentId) -> bool {
        companion_combat::can_use_foresight(&self.state, &self.ruleset_catalog, actor)
    }

    /// Reports whether this investigation has an active check eligible for Foresight.
    #[must_use]
    pub fn can_use_investigation_foresight(&self, source: &ContentId) -> bool {
        foresight_pool_size(&self.state, &self.ruleset_catalog).is_some()
            && !self.state.foresight_rolls.is_empty()
            && self
                .social_rules
                .secrets
                .available(&self.state, &self.social_rules.relationships, source)
                .is_ok_and(|source| {
                    source
                        .check
                        .as_ref()
                        .is_some_and(|check| !check.tags.contains(&crate::AbilityCheckTag::Passive))
                })
    }

    /// Previews an active investigation when Heroic Inspiration is available.
    /// The returned roll and difficulty do not change the game or random stream.
    #[must_use]
    pub fn investigation_inspiration_preview(&self, source: &ContentId) -> Option<(DiceRoll, u8)> {
        heroic_inspiration::investigation_preview(
            &self.state,
            &self.ruleset_catalog,
            &self.social_rules,
            source,
            &mut self.rng.clone(),
        )
    }

    /// Previews an eligible deciphering check without changing the random stream.
    #[must_use]
    pub fn cipher_inspiration_preview(&self, cipher: &ContentId) -> Option<(DiceRoll, i16)> {
        heroic_inspiration::cipher_preview(
            &self.state,
            &self.ruleset_catalog,
            cipher,
            &mut self.rng.clone(),
        )
    }

    /// Previews an active final exam check without changing progress or randomness.
    #[must_use]
    pub fn exam_inspiration_preview(&self, command: &crate::ExamCommand) -> Option<(DiceRoll, u8)> {
        heroic_inspiration::exam_preview(
            &self.state,
            &self.ruleset_catalog,
            &self.quest_rules,
            &self.social_rules.regions,
            command,
            &mut self.rng.clone(),
        )
    }

    /// Reports whether a discovered cipher has an active check eligible for Foresight.
    #[must_use]
    pub fn can_use_cipher_foresight(&self, cipher: &ContentId) -> bool {
        foresight_pool_size(&self.state, &self.ruleset_catalog).is_some()
            && !self.state.foresight_rolls.is_empty()
            && crate::cipher::decipher_request(&self.state, &self.ruleset_catalog, cipher).is_ok()
    }

    /// Reports whether the selected exam action can use a stored Foresight result.
    #[must_use]
    pub fn can_use_exam_foresight(&self, command: &crate::ExamCommand) -> bool {
        matches!(command, crate::ExamCommand::Take { .. })
            && foresight_pool_size(&self.state, &self.ruleset_catalog).is_some()
            && !self.state.foresight_rolls.is_empty()
            && crate::exam::validate_action(&self.state, &self.quest_rules, command)
                .is_ok_and(|exam| !exam.check.tags.contains(&crate::AbilityCheckTag::Passive))
    }

    /// Checks a proposed short-rest slot recovery without spending the feature.
    ///
    /// # Errors
    /// Returns a reason when the feature or selected slots are unavailable.
    pub fn preview_short_rest_slot_recovery(
        &self,
        slots: &std::collections::BTreeMap<u8, u8>,
    ) -> Result<(), String> {
        short_rest_slot_recovery::preview(&self.state, &self.ruleset_catalog, slots)
    }
}
