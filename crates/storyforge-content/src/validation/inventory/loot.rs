//! Checks loot tables and their scene and item references.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let loot_table_ids = validate_tables(campaign, diagnostics);
    let loot_path = Some(campaign.root.join("loot.ron"));
    let mut loot_container_ids = BTreeSet::new();
    for container in &campaign.loot.containers {
        if !loot_container_ids.insert(container.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-container-id",
                message: format!(
                    "loot container ID `{}` appears more than once",
                    container.id
                ),
                path: loot_path.clone(),
            });
        }
        if !scene_ids.contains(container.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-scene",
                message: format!(
                    "loot container `{}` targets missing scene `{}`",
                    container.id, container.scene
                ),
                path: loot_path.clone(),
            });
        }
        if !loot_table_ids.contains(container.table.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-table",
                message: format!(
                    "loot container `{}` references missing table `{}`",
                    container.id, container.table
                ),
                path: loot_path.clone(),
            });
        }
    }
}

fn validate_tables<'a>(
    campaign: &'a LoadedCampaign,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let loot_path = Some(campaign.root.join("loot.ron"));
    let mut loot_table_ids = BTreeSet::new();
    for table in &campaign.loot.tables {
        if !loot_table_ids.insert(table.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-table-id",
                message: format!("loot table ID `{}` appears more than once", table.id),
                path: loot_path.clone(),
            });
        }
        if let Err(error) = table.validate() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.invalid-table",
                message: error.to_string(),
                path: loot_path.clone(),
            });
        }
        for entry in &table.entries {
            for reward in &entry.rewards {
                let (item, expects_stack) = match reward {
                    storyforge_core::LootReward::Stack { item, .. } => (item, true),
                    storyforge_core::LootReward::Unique { item, .. } => (item, false),
                    storyforge_core::LootReward::Currency { .. } => continue,
                };
                let Some(definition) = campaign
                    .ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|definition| &definition.id == item)
                else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.missing-item",
                        message: format!(
                            "loot entry `{}` references missing item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let Some(inventory) = &definition.inventory else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.item-without-inventory-profile",
                        message: format!("loot reward item `{item}` has no inventory profile"),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let configured_as_stack = inventory.stack_limit.is_some();
                if expects_stack != configured_as_stack {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.reward-kind-mismatch",
                        message: format!(
                            "loot entry `{}` uses the wrong reward kind for item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                }
            }
        }
    }

    loot_table_ids
}
