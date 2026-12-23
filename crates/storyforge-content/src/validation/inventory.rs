//! Coordinates inventory reference validation.

use super::{Diagnostic, LoadedCampaign};
use std::collections::BTreeSet;

mod loot;
mod recipes;
mod shops;

pub(super) fn validate<'a>(
    campaign: &'a LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    loot::validate(campaign, scene_ids, diagnostics);
    shops::validate(campaign, diagnostics);
    recipes::validate(campaign, diagnostics)
}
