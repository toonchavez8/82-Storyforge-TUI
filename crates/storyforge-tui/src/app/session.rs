//! Campaign loading, recovery, and session initialization.

use super::{
    AccessibilitySettings, App, CampaignLaunchMode, CampaignMenuEntry, CharacterAggregate,
    CharacterCreationState, ContentPreference, CreationStage, Focus, GameCommand, GameEvent,
    LoadedCampaign, LoadedSave, Path, QuestSchoolCommand, Result, SAVE_SCHEMA_VERSION,
    SaveEnvelope, SavePayload, SaveSlot, SceneDefinition, Screen, StartMenuPage, campaign_engine,
    fs, initial_game_state, load_campaign, load_save, recoverable_write, save_path,
    validate_campaign, validate_saved_campaign_packs,
};

impl App {
    /// Applies preferences and prepares any campaign content notice.
    pub(crate) fn configure_settings(&mut self, settings: AccessibilitySettings) {
        self.settings = settings;
        self.content_notice = self.campaign.as_ref().and_then(|campaign| {
            (!campaign.manifest.content_tags.is_empty()).then(|| {
                campaign
                    .manifest
                    .content_tags
                    .iter()
                    .map(|tag| format!("{} — {}", tag.title, tag.description))
                    .collect()
            })
        });
        self.content_warning_declined = false;
    }

    /// Chooses the authored prose appropriate to the player's preferences.
    pub(crate) fn scene_body(&self, scene: &SceneDefinition) -> String {
        let preference = self.settings.preference(&scene.content_tags);
        if preference == ContentPreference::Skip && scene.skip_choice.is_some() {
            return "This optional scene is hidden by your content preference. Choose the skip action to continue.".into();
        }
        if preference != ContentPreference::Allow
            && let Some(body) = &scene.reduced_body
        {
            return body.join("\n\n");
        }
        scene.body.join("\n\n")
    }

    /// Discovers campaign directories for the start menu without starting one.
    ///
    /// Invalid campaigns remain visible with their diagnostic summary so a
    /// content author can see why a campaign cannot be launched.
    pub fn campaign_menu(root: &Path) -> Result<Self> {
        let mut choices = Vec::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let fallback_title = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Unnamed campaign")
                .to_owned();
            match load_campaign(&path) {
                Ok(campaign) => {
                    let diagnostics = validate_campaign(&campaign);
                    let errors = diagnostics
                        .iter()
                        .filter(|diagnostic| {
                            diagnostic.severity == storyforge_content::Severity::Error
                        })
                        .count();
                    choices.push(CampaignMenuEntry {
                        path,
                        title: campaign.manifest.name.clone(),
                        ruleset: campaign.manifest.rules_profile.to_string(),
                        error: (errors > 0).then(|| format!("{errors} validation error(s)")),
                    });
                }
                Err(error) => choices.push(CampaignMenuEntry {
                    path,
                    title: fallback_title,
                    ruleset: "unavailable".to_owned(),
                    error: Some(error.to_string()),
                }),
            }
        }
        choices.sort_by(|left, right| left.title.cmp(&right.title));
        let mut app = Self {
            screen: Screen::StartMenu,
            campaign_choices: choices,
            start_menu_page: StartMenuPage::Home,
            ..Self::default()
        };
        app.focus = Focus::Actions;
        Ok(app)
    }

    /// Loads a campaign pack and starts the engine at its entry scene.
    ///
    /// The campaign is validated before the TUI starts. If validation produces
    /// any errors, the app refuses to launch so players never see broken
    /// content.
    ///
    /// # Errors
    ///
    /// Returns an error when the campaign cannot be read or has validation
    /// errors.
    pub fn load_pack(path: &Path) -> Result<Self> {
        Self::load_pack_mode(path, CampaignLaunchMode::Load)
    }

    /// Loads a campaign without resuming its autosave.
    pub(crate) fn load_new_pack(path: &Path) -> Result<Self> {
        Self::load_pack_mode(path, CampaignLaunchMode::New)
    }

    /// Resumes with the explicitly selected local mods.
    pub(crate) fn load_pack_with_mods(path: &Path) -> Result<Self> {
        let selected = match storyforge_content::read_local_mods(path) {
            Ok(selected) => selected,
            Err(error) if path.join(".storyforge-save.ron").exists() => {
                return Ok(Self::save_recovery(format!(
                    "The local mod selection could not be read. Restore it before resuming.\n{error}"
                )));
            }
            Err(error) => return Err(error.into()),
        };
        let campaign = match storyforge_content::load_campaign_with_mods(path, &selected) {
            Ok(campaign) => campaign,
            Err(error) if path.join(".storyforge-save.ron").exists() => {
                return Ok(Self::save_recovery(format!(
                    "The selected mods could not be loaded. Restore the matching mods and try again.\n{error}"
                )));
            }
            Err(error) => return Err(error.into()),
        };
        Self::load_campaign_mode(campaign, CampaignLaunchMode::Load)
    }

    pub(in crate::app) fn save_recovery(message: String) -> Self {
        Self {
            recovery_message: Some(message),
            ..Self::default()
        }
    }

    /// Loads a validated campaign in either new or resume mode.
    pub(in crate::app) fn load_pack_mode(path: &Path, mode: CampaignLaunchMode) -> Result<Self> {
        let campaign = load_campaign(path)?;
        Self::load_campaign_mode(campaign, mode)
    }

    pub(in crate::app) fn campaign_save_recovery(campaign: &LoadedCampaign) -> Option<Self> {
        let text = fs::read_to_string(save_path(campaign)).ok()?;
        let envelope = ron::from_str::<SaveEnvelope>(&text).ok()?;
        if envelope.campaign_id != campaign.manifest.id {
            return None;
        }
        if envelope.content_fingerprint == campaign.fingerprint
            && ((!envelope.campaign_version.is_empty()
                && envelope.campaign_version != campaign.manifest.version)
                || envelope
                    .campaign_schema_version
                    .is_some_and(|version| version != campaign.manifest.schema_version))
        {
            return Some(Self::save_recovery(
                "The campaign identity does not match this save. Restore the matching campaign. The save has been left unchanged.".into(),
            ));
        }
        if envelope.mods != campaign.mods {
            let describe = |mods: &[storyforge_content::PackIdentity]| {
                mods.iter()
                    .map(|item| format!("{} {} ({})", item.id, item.version, item.fingerprint))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            return Some(Self::save_recovery(format!(
                "Restore the exact mods used by this save before resuming.\nRequired: {}\nSelected: {}\nThe save has been left unchanged.",
                describe(&envelope.mods),
                describe(&campaign.mods)
            )));
        }
        None
    }

    pub(in crate::app) fn check_campaign(campaign: &LoadedCampaign) -> Result<()> {
        let diagnostics = validate_campaign(campaign);
        let error_count = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == storyforge_content::Severity::Error)
            .count();
        if error_count > 0 {
            return Err(color_eyre::eyre::eyre!(
                "campaign validation failed with {error_count} error(s)"
            ));
        }
        Ok(())
    }

    pub(in crate::app) fn load_campaign_mode(
        campaign: LoadedCampaign,
        mode: CampaignLaunchMode,
    ) -> Result<Self> {
        if mode == CampaignLaunchMode::Load
            && let Some(recovery) = Self::campaign_save_recovery(&campaign)
        {
            return Ok(recovery);
        }
        Self::check_campaign(&campaign)?;

        let LoadedSave {
            envelope: save,
            notice,
            needs_rewrite: save_needs_rewrite,
            protected,
        } = if mode == CampaignLaunchMode::Load {
            load_save(&campaign)?
        } else {
            LoadedSave {
                envelope: None,
                notice: None,
                needs_rewrite: false,
                protected: false,
            }
        };
        if protected {
            return Ok(Self::save_recovery(
                notice.expect("protected saves have recovery instructions"),
            ));
        }
        let mut needs_rewrite = save_needs_rewrite;
        let state = match save.as_ref() {
            Some(save) => save.payload.game.clone(),
            None => initial_game_state(&campaign)?,
        };
        validate_saved_campaign_packs(&campaign, &state)?;
        let has_character = save
            .as_ref()
            .and_then(|save| save.payload.game.player_character.as_ref())
            .is_some();

        let dice_history = save
            .as_ref()
            .map_or_else(Vec::new, |save| save.payload.dice_log.clone());
        let mut app = Self {
            engine: campaign_engine(state, &campaign)?,
            campaign: Some(campaign),
            creation: save
                .as_ref()
                .map_or_else(CharacterCreationState::new_random, |save| {
                    save.payload.creation.clone()
                }),
            creation_log: save
                .as_ref()
                .map_or_else(Vec::new, |save| save.payload.creation_log.clone()),
            character: save
                .as_ref()
                .and_then(|save| save.payload.game.player_character.clone()),
            creation_message: notice,
            screen: if has_character {
                Screen::Story
            } else {
                Screen::Creation
            },
            ..Self::default()
        };
        if save.is_none()
            && app
                .campaign
                .as_ref()
                .is_some_and(|campaign| !campaign.ruleset.catalog.creation_steps.is_empty())
        {
            app.creation.stage = CreationStage::Configured;
            app.creation.configured_step = 0;
        }
        app.initialize_world();
        needs_rewrite |= app.upgrade_legacy_character()?;
        if save.is_some() && app.engine.state().short_rest_hit_dice_spent.is_none() {
            needs_rewrite |= app.synchronize_loaded_campaign_progress();
        }
        app.dice_tray.restore_history(dice_history);
        if app.engine.state().short_rest_hit_dice_spent.is_some() {
            app.begin_short_rest();
        }
        if needs_rewrite {
            app.persist_save()?;
        }
        Ok(app)
    }

    pub(in crate::app) fn upgrade_legacy_character(&mut self) -> Result<bool> {
        if self.engine.state().character.is_some() {
            return Ok(false);
        }
        let Some(legacy) = self.engine.state().player_character.as_ref() else {
            return Ok(false);
        };
        let campaign = self
            .campaign
            .as_ref()
            .expect("loaded app campaign should be present");
        let aggregate = CharacterAggregate::from_legacy_with_catalog(
            legacy,
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
            &campaign.ruleset.catalog,
        )?;
        self.engine
            .dispatch(GameCommand::InstallCharacterAggregate {
                character: Box::new(aggregate),
            });
        Ok(true)
    }

    /// Loads the highlighted campaign and replaces the start-menu state.
    pub(in crate::app) fn confirm_campaign_selection(&mut self, mode: CampaignLaunchMode) {
        let Some(choice) = self.campaign_choices.get(self.campaign_selected).cloned() else {
            self.creation_message = Some("No campaigns were found.".to_owned());
            return;
        };
        if let Some(error) = choice.error {
            self.creation_message = Some(format!("{} cannot start: {error}", choice.title));
            return;
        }
        let result = match mode {
            CampaignLaunchMode::New => Self::load_new_pack(&choice.path),
            CampaignLaunchMode::Load => Self::load_pack(&choice.path),
        };
        match result {
            Ok(mut app) => {
                app.configure_settings(self.settings.clone());
                *self = app;
            }
            Err(error) => self.creation_message = Some(error.to_string()),
        }
    }

    // A newer campaign can introduce quests and sessions after a save was made.
    pub(in crate::app) fn synchronize_loaded_campaign_progress(&mut self) -> bool {
        if self.engine.state().character.is_none() || self.engine.state().world.is_none() {
            return false;
        }
        let mut changed = false;
        for command in [
            QuestSchoolCommand::UpdateClasses,
            QuestSchoolCommand::ReevaluateQuests,
        ] {
            let events = self
                .engine
                .dispatch_interactive(GameCommand::QuestSchool(Box::new(command)));
            changed |= events
                .iter()
                .any(|event| matches!(event, GameEvent::QuestSchool(_)));
        }
        changed
    }

    /// Installs the campaign world for new saves while preserving loaded worlds.
    pub(in crate::app) fn initialize_world(&mut self) {
        let Some(campaign) = self.campaign.as_ref() else {
            return;
        };
        if self.engine.state().world.is_some() {
            return;
        }
        let Some(start) = campaign.world.locations.iter().find(|location| {
            campaign
                .world
                .starting_location
                .as_ref()
                .is_some_and(|id| location.id == *id)
        }) else {
            return;
        };
        let mut world = storyforge_core::WorldState::new(
            start.id.clone(),
            start.can_rest,
            campaign.world.schedules.clone(),
        );
        world.lunar_cycle = campaign.world.lunar_cycle;
        self.engine.dispatch_interactive(GameCommand::InstallWorld {
            world: Box::new(world),
        });
    }

    /// Writes the completed character and creation state for the next launch.
    pub(in crate::app) fn persist_save(&self) -> Result<()> {
        let Some(campaign) = &self.campaign else {
            return Ok(());
        };
        let save = SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: campaign.manifest.id.clone(),
            campaign_version: campaign.manifest.version.clone(),
            campaign_schema_version: Some(campaign.manifest.schema_version),
            ruleset_id: campaign.ruleset.manifest.id.to_string(),
            ruleset_version: campaign.ruleset.manifest.version.clone(),
            ruleset_fingerprint: campaign.ruleset.fingerprint.clone(),
            slot: SaveSlot::Autosave,
            content_fingerprint: campaign.fingerprint.clone(),
            mods: campaign.mods.clone(),
            payload: SavePayload {
                creation: self.creation.clone(),
                game: self.engine.state().clone(),
                creation_log: self.creation_log.clone(),
                dice_log: self.dice_tray.history.clone(),
            },
        };
        let text = ron::ser::to_string_pretty(&save, ron::ser::PrettyConfig::default())?;
        recoverable_write(&save_path(campaign), &text)?;
        Ok(())
    }
}
