//! Record creation commands, rolls, and stage transitions.

use super::super::{
    App, CreationCommand, CreationEvent, CreationStage, CreationStepKind, Focus,
    apply_creation_events, creation_stage_uses_actions, handle_creation_command_with_catalog,
};

impl App {
    /// Turns accepted creation events into compact narrative progress notes.
    pub(in crate::app) fn creation_event_line(event: &CreationEvent) -> Option<&'static str> {
        match event {
            CreationEvent::ConfiguredOptionSelected { .. } => Some("A choice is recorded."),
            CreationEvent::ConfiguredOptionRemoved { .. } => Some("A choice is reconsidered."),
            CreationEvent::PronounsSet { .. } => Some("Your identity is clear."),
            CreationEvent::BackgroundChosen { .. } => Some("You choose where your story began."),
            CreationEvent::TraitAdded { .. } => Some("A trait takes shape."),
            CreationEvent::TraitRemoved { .. } => Some("You reconsider one part of yourself."),
            CreationEvent::CastingStyleChosen { .. } => Some("You find a way to cast."),
            CreationEvent::StudyInterestChosen { .. } => Some("A subject catches your attention."),
            CreationEvent::AffiliationChosen { .. } => {
                Some("You find a first circle at the academy.")
            }
            CreationEvent::EquipmentPackageChosen { .. } => {
                Some("Lantern Row sends you on with supplies.")
            }
            CreationEvent::CompanionInspected { .. } => {
                Some("You take time to meet a possible companion.")
            }
            CreationEvent::CompanionChosen { .. } => Some("A companion chooses to come along."),
            CreationEvent::WandCandidatesRegistered { .. } => {
                Some("The wand trial offers a small set of candidates.")
            }
            CreationEvent::WandChosen { .. } => Some("One wand answers your hand."),
            CreationEvent::AbilityMethodChosen { .. } => {
                Some("Your method for shaping ability is set.")
            }
            CreationEvent::AbilityScoresRolled { .. } => Some("Six scores tumble onto the table."),
            CreationEvent::AbilityScoresConfirmed { .. } => {
                Some("Your abilities are ready for the academy.")
            }
            CreationEvent::AbilityAdjustmentChosen { .. } => {
                Some("An ability grows into its new shape.")
            }
            CreationEvent::AbilityAdjustmentRemoved { .. } => {
                Some("You reconsider where an ability increase belongs.")
            }
            CreationEvent::ConfiguredStepChanged { .. }
            | CreationEvent::DiceRolled { .. }
            | CreationEvent::RolledScoreAssigned { .. }
            | CreationEvent::PointBuyAdjusted { .. }
            | CreationEvent::AbilityScoreRerolled { .. }
            | CreationEvent::StageReverted { .. }
            | CreationEvent::CreationConfirmed
            | CreationEvent::CreationRejected { .. }
            | CreationEvent::AgeSet { .. }
            | CreationEvent::NameSet { .. }
            | CreationEvent::NameCleared => None,
            CreationEvent::StageAdvanced { stage } => match stage {
                CreationStage::Background => Some("The first choices are waiting."),
                CreationStage::Traits => Some("Now choose the traits you carry with you."),
                CreationStage::CastingStyle => Some("Find your approach to magic."),
                CreationStage::StudyInterest => Some("Choose what you will study at the academy."),
                CreationStage::MarketArrival => Some("Lantern Row opens its lamps."),
                CreationStage::EquipmentShop => Some("The shops have their doors open."),
                CreationStage::CompanionShop => Some("Something living is waiting to meet you."),
                CreationStage::WandShop => {
                    Some("The quiet bough keeps its best drawers for this moment.")
                }
                CreationStage::AbilityScores => Some("Now shape the abilities you will carry."),
                CreationStage::Review => Some("Your choices are gathered for review."),
                CreationStage::Complete => Some("The academy has a place for you."),
                CreationStage::Configured | CreationStage::Identity => None,
            },
            CreationEvent::CharacterCreated => {
                Some("Your character is ready. The opening scene begins.")
            }
        }
    }

    /// Records command events, applies them, and preserves rejection text for the UI.
    #[allow(clippy::needless_pass_by_value)]
    pub(in crate::app) fn dispatch_creation(&mut self, command: CreationCommand) -> bool {
        let catalog = self.creation_catalog_ids();
        let events = handle_creation_command_with_catalog(
            &self.creation,
            &command,
            catalog.as_core(
                self.campaign
                    .as_ref()
                    .map(|campaign| &campaign.ruleset.catalog),
            ),
        );
        self.record_creation_rolls(&events);
        self.creation_message = events.iter().find_map(|event| match event {
            CreationEvent::CreationRejected { reason } => Some(reason.clone()),
            _ => None,
        });
        let accepted = self.creation_message.is_none();
        apply_creation_events(&mut self.creation, &events);
        self.creation_log.extend(
            events
                .iter()
                .filter_map(Self::creation_event_line)
                .map(str::to_owned),
        );
        accepted
    }

    /// Sends every creation dice event to the shared tray before applying the result.
    pub(in crate::app) fn record_creation_rolls(&mut self, events: &[CreationEvent]) {
        for event in events {
            if let CreationEvent::DiceRolled { roll } = event {
                self.dice_tray.record((**roll).clone());
            }
        }
    }

    /// Advances to the next stage after a completed selection and resets its cursor.
    pub(in crate::app) fn advance_creation(&mut self) {
        if self.dispatch_creation(CreationCommand::AdvanceStage) {
            self.creation_selected = 0;
            if self.creation_step_uses_actions() {
                self.select_focus(Focus::Actions);
            }
        }
    }

    pub(in crate::app) fn creation_step_uses_actions(&self) -> bool {
        if self.creation.stage == CreationStage::Configured {
            return self.configured_creation_step().is_some_and(|step| {
                matches!(
                    step.kind,
                    CreationStepKind::Category(_)
                        | CreationStepKind::AbilityScores
                        | CreationStepKind::AbilityAdjustments
                )
            });
        }
        creation_stage_uses_actions(self.creation.stage)
    }

    /// Generates a stable three-wand trial only when the saved draft has none.
    pub(in crate::app) fn ensure_wand_candidates(&mut self) {
        if self.creation.stage != CreationStage::WandShop {
            return;
        }
        if !self.creation.wand_candidates.is_empty() {
            return;
        }
        // Resolve the visible options through the same campaign/ruleset path as
        // the wand screen. Campaigns may intentionally leave this section empty
        // when their selected ruleset owns the wand definitions.
        let options = self.creation_options();
        let count = options.len().min(3);
        if count == 0 {
            return;
        }
        let start =
            usize::try_from(self.creation.candidate_seed % options.len() as u64).unwrap_or(0);
        let candidates = (0..count)
            .map(|offset| options[(start + offset) % options.len()].id.clone())
            .collect();
        self.dispatch_creation(CreationCommand::RegisterWandCandidates { candidates });
    }
}
