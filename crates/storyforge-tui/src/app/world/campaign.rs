//! Campaign progress and protected transition saves.

use super::super::{
    App, ContentId, Focus, GameCommand, GameEvent, OpenOptions, PathBuf, Result, Screen, fs, io,
    save_path,
};

impl App {
    /// Lists actions available in the current campaign arc.
    pub(crate) fn campaign_options(&self) -> Vec<(String, storyforge_core::CampaignCommand)> {
        use storyforge_core::CampaignCommand;
        let rules = self.engine.campaign_rules();
        rules
            .available_commands(self.engine.state())
            .into_iter()
            .map(|command| {
                let label = match &command {
                    CampaignCommand::RecordDecision { decision } => rules
                        .definition()
                        .and_then(|definition| {
                            definition
                                .decisions
                                .iter()
                                .find(|item| item.id == *decision)
                        })
                        .map_or_else(|| decision.to_string(), |item| item.summary.clone()),
                    CampaignCommand::BeginTransition => "Preview next arc".into(),
                    CampaignCommand::ConfirmTransition => "Confirm transition".into(),
                    CampaignCommand::CancelTransition => "Cancel transition".into(),
                    CampaignCommand::EvaluateEndings => "Evaluate endings".into(),
                    CampaignCommand::ChooseEnding { ending } => rules
                        .definition()
                        .and_then(|definition| {
                            definition.endings.iter().find(|item| item.id == *ending)
                        })
                        .map_or_else(|| ending.to_string(), |item| item.title.clone()),
                };
                (label, command)
            })
            .collect()
    }

    pub(in crate::app) fn protect_transition_save(&self, arc: &ContentId) -> Result<PathBuf> {
        let campaign = self
            .campaign
            .as_ref()
            .ok_or_else(|| color_eyre::eyre::eyre!("no campaign is loaded"))?;
        self.persist_save()?;
        let source = save_path(campaign);
        for index in 0_u32..1000 {
            let path = campaign
                .root
                .join(format!(".storyforge-transition-{arc}-{index}.ron"));
            let mut backup = match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            };
            io::copy(&mut fs::File::open(&source)?, &mut backup)?;
            backup.sync_all()?;
            return Ok(path);
        }
        color_eyre::eyre::bail!("no unused transition backup name is available")
    }

    pub(in crate::app) fn confirm_campaign_action(&mut self) {
        let Some((_, command)) = self
            .campaign_options()
            .get(self.campaign_progress_selected)
            .cloned()
        else {
            return;
        };
        let protected_source = match &command {
            storyforge_core::CampaignCommand::ConfirmTransition => self
                .engine
                .state()
                .campaign
                .as_ref()
                .and_then(|progress| progress.pending.as_ref())
                .map(|preview| preview.source.clone()),
            storyforge_core::CampaignCommand::ChooseEnding { .. } => self
                .engine
                .state()
                .campaign
                .as_ref()
                .map(|progress| progress.active_arc.clone()),
            _ => None,
        };
        if let Some(source) = protected_source
            && let Err(error) = self.protect_transition_save(&source)
        {
            self.creation_message = Some(format!("Could not protect the transition save: {error}"));
            return;
        }
        let transition = command == storyforge_core::CampaignCommand::ConfirmTransition;
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Campaign(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.campaign_progress_selected = 0;
        self.creation_message = self
            .persist_save()
            .err()
            .map(|error| format!("Saving failed: {error}"));
        if transition {
            self.screen = Screen::Story;
            self.select_focus(Focus::Actions);
        }
    }
}
