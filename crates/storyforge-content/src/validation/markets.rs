//! Checks character creation markets against their catalogs.

use super::{BTreeSet, CreationShopKind, Diagnostic, LoadedCampaign, Severity};

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Creation markets must point at real arrival scenes and only sell IDs
    // from the catalog section that matches the shop kind.
    let creation_ids = [
        (
            CreationShopKind::Equipment,
            campaign
                .creation
                .equipment_packages
                .iter()
                .map(|option| option.id.as_str())
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Companion,
            campaign
                .creation
                .companions
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Familiar
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Wand,
            campaign
                .creation
                .wands
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Wand
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
    ];

    for market in &campaign.markets {
        if !scene_ids.contains(market.arrival_scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "market.missing-arrival-scene",
                message: format!(
                    "market `{}` targets missing arrival scene `{}`",
                    market.id, market.arrival_scene
                ),
                path: None,
            });
        }

        let mut shop_ids = BTreeSet::new();
        for shop in &market.shops {
            if !shop_ids.insert(shop.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "market.duplicate-shop-id",
                    message: format!("market `{}` repeats shop ID `{}`", market.id, shop.id),
                    path: None,
                });
            }

            if let Some((_, valid_ids)) = creation_ids.iter().find(|(kind, _)| *kind == shop.kind) {
                for item in &shop.inventory {
                    if !valid_ids.contains(item.as_str()) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "market.unknown-inventory-id",
                            message: format!(
                                "shop `{}` sells `{}` outside its catalog section",
                                shop.id, item
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }
}
