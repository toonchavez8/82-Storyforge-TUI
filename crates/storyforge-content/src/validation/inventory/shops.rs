//! Checks runtime shops and stock references.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};
use crate::ShopDefinition;

pub(super) fn validate(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    // Runtime shop records reference world locations and inventory-backed
    // ruleset items. Creation markets above remain a separate choice flow.
    let shop_path = Some(campaign.root.join("shops.ron"));
    let mut runtime_shop_ids = BTreeSet::new();
    for shop in &campaign.shops.shops {
        if !runtime_shop_ids.insert(shop.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.duplicate-id",
                message: format!("runtime shop ID `{}` appears more than once", shop.id),
                path: shop_path.clone(),
            });
        }
        if shop.title.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.empty-title",
                message: format!("runtime shop `{}` has an empty title", shop.id),
                path: shop_path.clone(),
            });
        }
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == shop.location)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.missing-location",
                message: format!(
                    "runtime shop `{}` references missing location `{}`",
                    shop.id, shop.location
                ),
                path: shop_path.clone(),
            });
        }

        validate_products(campaign, shop, diagnostics);
    }
}

fn validate_products(
    campaign: &LoadedCampaign,
    shop: &ShopDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let shop_path = Some(campaign.root.join("shops.ron"));
    let mut products = BTreeSet::new();
    for product in &shop.products {
        if let Some(option) = &product.required_option
            && !campaign
                .ruleset
                .catalog
                .options
                .iter()
                .any(|entry| &entry.id == option)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.missing-required-option",
                message: format!(
                    "runtime shop `{}` product `{}` references missing option `{option}`",
                    shop.id, product.item
                ),
                path: shop_path.clone(),
            });
        }
        if !products.insert(product.item.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.duplicate-product",
                message: format!(
                    "runtime shop `{}` repeats product `{}`",
                    shop.id, product.item
                ),
                path: shop_path.clone(),
            });
        }
        let Some(item) = campaign
            .ruleset
            .catalog
            .items
            .iter()
            .find(|item| item.id == product.item)
        else {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.missing-item",
                message: format!(
                    "runtime shop `{}` sells missing item `{}`",
                    shop.id, product.item
                ),
                path: shop_path.clone(),
            });
            continue;
        };
        if item.inventory.is_none() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.item-without-inventory-profile",
                message: format!(
                    "runtime shop product `{}` has no inventory profile",
                    product.item
                ),
                path: shop_path.clone(),
            });
        }
        if product.modifiers.apply(product.base_unit_price).is_err()
            || product
                .buyback
                .is_some_and(|buyback| buyback.modifiers.apply(buyback.base_unit_price).is_err())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.invalid-price",
                message: format!(
                    "runtime shop `{}` has a price that overflows for `{}`",
                    shop.id, product.item
                ),
                path: shop_path.clone(),
            });
        }
    }
}
