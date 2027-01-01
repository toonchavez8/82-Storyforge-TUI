//! Story presentation facade.

mod actions;
mod panel;

pub(super) use actions::{render_actions_panel, render_map_actions};
pub(super) use panel::{
    foresight_roll_labels, foresight_story_hint, hunted_tracking_text, inspiration_summary,
    inspiration_text, render_detail_grid, render_story_panel,
};
pub(crate) use panel::{magic_sense_text, visual_observation_text};
