//! Academy campaign changes applied when older saves resume.

use super::{
    ContentId, GameEvent, GameState, InventoryRules, LoadedCampaign, LootRules, MagicRules, Money,
    Result, is_recent_academy_ruleset,
};

#[expect(
    clippy::too_many_lines,
    reason = "the supported legacy ruleset versions stay auditable together"
)]
pub(super) fn apply_academy_market_upgrade(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    if campaign.manifest.id != "academy-demo"
        || !matches!(
            campaign.ruleset.manifest.version.as_str(),
            "1.4-storyforge.22"
                | "1.4-storyforge.23"
                | "1.4-storyforge.24"
                | "1.4-storyforge.25"
                | "1.4-storyforge.26"
                | "1.4-storyforge.27"
                | "1.4-storyforge.28"
                | "1.4-storyforge.29"
                | "1.4-storyforge.30"
                | "1.4-storyforge.31"
                | "1.4-storyforge.32"
                | "1.4-storyforge.33"
                | "1.4-storyforge.34"
                | "1.4-storyforge.35"
                | "1.4-storyforge.36"
                | "1.4-storyforge.37"
                | "1.4-storyforge.38"
                | "1.4-storyforge.39"
                | "1.4-storyforge.40"
                | "1.4-storyforge.41"
                | "1.4-storyforge.42"
                | "1.4-storyforge.43"
                | "1.4-storyforge.44"
                | "1.4-storyforge.45"
                | "1.4-storyforge.46"
                | "1.4-storyforge.47"
                | "1.4-storyforge.48"
                | "1.4-storyforge.49"
                | "1.4-storyforge.50"
                | "1.4-storyforge.51"
                | "1.4-storyforge.52"
                | "1.4-storyforge.53"
                | "1.4-storyforge.54"
                | "1.4-storyforge.55"
                | "1.4-storyforge.56"
                | "1.4-storyforge.57"
                | "1.4-storyforge.58"
                | "1.4-storyforge.59"
                | "1.4-storyforge.60"
                | "1.4-storyforge.61"
                | "1.4-storyforge.62"
                | "1.4-storyforge.63"
                | "1.4-storyforge.64"
                | "1.4-storyforge.65"
                | "1.4-storyforge.66"
                | "1.4-storyforge.67"
                | "1.4-storyforge.68"
                | "1.4-storyforge.69"
                | "1.4-storyforge.70"
                | "1.4-storyforge.71"
                | "1.4-storyforge.72"
                | "1.4-storyforge.73"
                | "1.4-storyforge.74"
                | "1.4-storyforge.75"
                | "1.4-storyforge.76"
                | "1.4-storyforge.77"
                | "1.4-storyforge.78"
                | "1.4-storyforge.79"
                | "1.4-storyforge.80"
                | "1.4-storyforge.81"
                | "1.4-storyforge.82"
                | "1.4-storyforge.83"
                | "1.4-storyforge.84"
                | "1.4-storyforge.85"
                | "1.4-storyforge.86"
                | "1.4-storyforge.87"
                | "1.4-storyforge.88"
                | "1.4-storyforge.89"
                | "1.4-storyforge.90"
                | "1.4-storyforge.91"
                | "1.4-storyforge.92"
                | "1.4-storyforge.93"
                | "1.4-storyforge.94"
                | "1.4-storyforge.95"
                | "1.4-storyforge.96"
                | "1.4-storyforge.97"
                | "1.4-storyforge.98"
                | "1.4-storyforge.99"
                | "1.4-storyforge.100"
                | "1.4-storyforge.101"
                | "1.4-storyforge.102"
                | "1.4-storyforge.103"
                | "1.4-storyforge.104"
                | "1.4-storyforge.105"
                | "1.4-storyforge.106"
                | "1.4-storyforge.107"
                | "1.4-storyforge.108"
                | "1.4-storyforge.109"
                | "1.4-storyforge.110"
                | "1.4-storyforge.111"
                | "1.4-storyforge.112"
                | "1.4-storyforge.113"
                | "1.4-storyforge.114"
                | "1.4-storyforge.115"
                | "1.4-storyforge.116"
                | "1.4-storyforge.117"
                | "1.4-storyforge.118"
                | "1.4-storyforge.119"
                | "1.4-storyforge.120"
                | "1.4-storyforge.121"
                | "1.4-storyforge.122"
                | "1.4-storyforge.123"
                | "1.4-storyforge.124"
                | "1.4-storyforge.125"
                | "1.4-storyforge.126"
                | "1.4-storyforge.127"
                | "1.4-storyforge.128"
                | "1.4-storyforge.129"
                | "1.4-storyforge.130"
                | "1.4-storyforge.131"
                | "1.4-storyforge.132"
                | "1.4-storyforge.133"
                | "1.4-storyforge.134"
                | "1.4-storyforge.135"
                | "1.4-storyforge.136"
                | "1.4-storyforge.137"
                | "1.4-storyforge.138"
                | "1.4-storyforge.139"
                | "1.4-storyforge.140"
                | "1.4-storyforge.141"
                | "1.4-storyforge.142"
                | "1.4-storyforge.143"
                | "1.4-storyforge.144"
                | "1.4-storyforge.145"
                | "1.4-storyforge.146"
                | "1.4-storyforge.147"
                | "1.4-storyforge.148"
                | "1.4-storyforge.149"
                | "1.4-storyforge.150"
                | "1.4-storyforge.151"
                | "1.4-storyforge.152"
                | "1.4-storyforge.153"
                | "1.4-storyforge.154"
                | "1.4-storyforge.155"
                | "1.4-storyforge.156"
                | "1.4-storyforge.157"
                | "1.4-storyforge.158"
                | "1.4-storyforge.159"
                | "1.4-storyforge.160"
                | "1.4-storyforge.161"
                | "1.4-storyforge.162"
                | "1.4-storyforge.163"
                | "1.4-storyforge.164"
                | "1.4-storyforge.165"
                | "1.4-storyforge.166"
                | "1.4-storyforge.167"
                | "1.4-storyforge.168"
                | "1.4-storyforge.169"
                | "1.4-storyforge.170"
                | "1.4-storyforge.171"
                | "1.4-storyforge.172"
                | "1.4-storyforge.173"
                | "1.4-storyforge.174"
                | "1.4-storyforge.175"
                | "1.4-storyforge.176"
                | "1.4-storyforge.177"
                | "1.4-storyforge.178"
                | "1.4-storyforge.179"
                | "1.4-storyforge.180"
                | "1.4-storyforge.181"
                | "1.4-storyforge.182"
                | "1.4-storyforge.183"
                | "1.4-storyforge.184"
                | "1.4-storyforge.185"
                | "1.4-storyforge.186"
                | "1.4-storyforge.187"
                | "1.4-storyforge.188"
                | "1.4-storyforge.189"
                | "1.4-storyforge.190"
                | "1.4-storyforge.191"
                | "1.4-storyforge.192"
                | "1.4-storyforge.193"
                | "1.4-storyforge.194"
                | "1.4-storyforge.195"
                | "1.4-storyforge.196"
                | "1.4-storyforge.197"
                | "1.4-storyforge.198"
                | "1.4-storyforge.199"
                | "1.4-storyforge.200"
                | "1.4-storyforge.201"
                | "1.4-storyforge.202"
                | "1.4-storyforge.203"
                | "1.4-storyforge.204"
                | "1.4-storyforge.205"
                | "1.4-storyforge.206"
                | "1.4-storyforge.207"
                | "1.4-storyforge.208"
                | "1.4-storyforge.209"
                | "1.4-storyforge.210"
                | "1.4-storyforge.211"
                | "1.4-storyforge.212"
                | "1.4-storyforge.213"
                | "1.4-storyforge.214"
                | "1.4-storyforge.215"
                | "1.4-storyforge.216"
                | "1.4-storyforge.217"
                | "1.4-storyforge.218"
                | "1.4-storyforge.219"
                | "1.4-storyforge.220"
                | "1.4-storyforge.221"
                | "1.4-storyforge.222"
                | "1.4-storyforge.223"
                | "1.4-storyforge.224"
                | "1.4-storyforge.225"
                | "1.4-storyforge.226"
                | "1.4-storyforge.227"
                | "1.4-storyforge.228"
                | "1.4-storyforge.229"
                | "1.4-storyforge.230"
                | "1.4-storyforge.231"
                | "1.4-storyforge.232"
                | "1.4-storyforge.233"
                | "1.4-storyforge.234"
                | "1.4-storyforge.235"
                | "1.4-storyforge.236"
                | "1.4-storyforge.237"
                | "1.4-storyforge.238"
                | "1.4-storyforge.239"
                | "1.4-storyforge.240"
                | "1.4-storyforge.241"
                | "1.4-storyforge.242"
        )
    {
        return Ok(());
    }
    let market = ContentId::new("academy.shop.lantern-apothecary")?;
    if state.shops.contains_key(&market) {
        return Ok(());
    }
    if let Some(shop) = campaign
        .runtime_shops()?
        .into_iter()
        .find(|shop| shop.id() == &market)
    {
        state.shops.insert(market, shop);
        state
            .inventory
            .ensure_capacity(campaign.manifest.inventory_capacity);
        if state.money == Money::ZERO {
            state.money = campaign.manifest.starting_money;
        }
    }
    Ok(())
}

// Add the new product without resetting stock or balances in an existing save.
pub(super) fn upgrade_academy_special_stock(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    let version = campaign.ruleset.manifest.version.as_str();
    if campaign.manifest.id != "academy-demo"
        || !is_recent_academy_ruleset(version)
        || version == "1.4-storyforge.154"
    {
        return Ok(());
    }
    let shop_id = ContentId::new("academy.shop.lantern-apothecary")?;
    let Some(shop) = state.shops.get_mut(&shop_id) else {
        return Ok(());
    };
    for item in [
        "academy.item.concentrated-mending-tonic",
        "academy.item.animal-blood-flask",
    ] {
        let item_id = ContentId::new(item)?;
        if shop.stock(&item_id).is_some() {
            continue;
        }
        let Some(product) = campaign
            .shops
            .shops
            .iter()
            .find(|entry| entry.id == shop_id)
            .and_then(|entry| {
                entry
                    .products
                    .iter()
                    .find(|product| product.item == item_id)
            })
        else {
            continue;
        };
        shop.define_product(
            product.item.clone(),
            product.stock,
            product.base_unit_price,
            product.modifiers,
        )?;
        if let Some(option) = &product.required_option {
            shop.set_purchase_requirement(&product.item, option.clone())?;
        }
    }
    Ok(())
}

// Older Academy saves predate the inscription stall. Preserve existing shops.
pub(super) fn add_academy_inscription_shop(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    if campaign.manifest.id != "academy-demo"
        || !matches!(
            campaign.ruleset.manifest.version.as_str(),
            "1.4-storyforge.160"
                | "1.4-storyforge.161"
                | "1.4-storyforge.162"
                | "1.4-storyforge.163"
                | "1.4-storyforge.164"
                | "1.4-storyforge.165"
                | "1.4-storyforge.166"
                | "1.4-storyforge.167"
                | "1.4-storyforge.168"
                | "1.4-storyforge.169"
                | "1.4-storyforge.170"
                | "1.4-storyforge.171"
                | "1.4-storyforge.172"
                | "1.4-storyforge.173"
                | "1.4-storyforge.174"
                | "1.4-storyforge.175"
                | "1.4-storyforge.176"
                | "1.4-storyforge.177"
                | "1.4-storyforge.178"
                | "1.4-storyforge.179"
                | "1.4-storyforge.180"
                | "1.4-storyforge.181"
                | "1.4-storyforge.182"
                | "1.4-storyforge.183"
                | "1.4-storyforge.184"
                | "1.4-storyforge.185"
                | "1.4-storyforge.186"
                | "1.4-storyforge.187"
                | "1.4-storyforge.188"
                | "1.4-storyforge.189"
                | "1.4-storyforge.190"
                | "1.4-storyforge.191"
                | "1.4-storyforge.192"
                | "1.4-storyforge.193"
                | "1.4-storyforge.194"
                | "1.4-storyforge.195"
                | "1.4-storyforge.196"
                | "1.4-storyforge.197"
                | "1.4-storyforge.198"
                | "1.4-storyforge.199"
                | "1.4-storyforge.200"
                | "1.4-storyforge.201"
                | "1.4-storyforge.202"
                | "1.4-storyforge.203"
                | "1.4-storyforge.204"
                | "1.4-storyforge.205"
                | "1.4-storyforge.206"
                | "1.4-storyforge.207"
                | "1.4-storyforge.208"
                | "1.4-storyforge.209"
                | "1.4-storyforge.210"
                | "1.4-storyforge.211"
                | "1.4-storyforge.212"
                | "1.4-storyforge.213"
                | "1.4-storyforge.214"
                | "1.4-storyforge.215"
                | "1.4-storyforge.216"
                | "1.4-storyforge.217"
                | "1.4-storyforge.218"
                | "1.4-storyforge.219"
                | "1.4-storyforge.220"
                | "1.4-storyforge.221"
                | "1.4-storyforge.222"
                | "1.4-storyforge.223"
                | "1.4-storyforge.224"
                | "1.4-storyforge.225"
                | "1.4-storyforge.226"
                | "1.4-storyforge.227"
                | "1.4-storyforge.228"
                | "1.4-storyforge.229"
                | "1.4-storyforge.230"
                | "1.4-storyforge.231"
                | "1.4-storyforge.232"
                | "1.4-storyforge.233"
                | "1.4-storyforge.234"
                | "1.4-storyforge.235"
                | "1.4-storyforge.236"
                | "1.4-storyforge.237"
                | "1.4-storyforge.238"
                | "1.4-storyforge.239"
                | "1.4-storyforge.240"
                | "1.4-storyforge.241"
                | "1.4-storyforge.242"
        )
    {
        return Ok(());
    }
    let shop_id = ContentId::new("academy.shop.inscription-supplies")?;
    if !state.shops.contains_key(&shop_id)
        && let Some(shop) = campaign
            .runtime_shops()?
            .into_iter()
            .find(|shop| shop.id() == &shop_id)
    {
        state.shops.insert(shop_id, shop);
    }
    Ok(())
}

// Preserve existing shop balances and sold-out stock when adding new supplies.
pub(super) fn add_academy_potion_supplies(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    if campaign.manifest.id != "academy-demo" {
        return Ok(());
    }
    let shop_id = ContentId::new("academy.shop.lantern-apothecary")?;
    let Some(shop) = state.shops.get_mut(&shop_id) else {
        return Ok(());
    };
    let Some(definition) = campaign.shops.shops.iter().find(|shop| shop.id == shop_id) else {
        return Ok(());
    };
    for product in &definition.products {
        if matches!(
            product.item.as_str(),
            "ww.item.murtlap-tentacles"
                | "ww.item.spirit-of-myrrh"
                | "ww.item.star-grass"
                | "ww.item.vervain-infusion"
                | "ww.item.staghorn-mushroom"
                | "ww.item.wiggentree-bark"
                | "ww.item.honeywater"
                | "ww.item.asphodel-root-powder"
                | "ww.item.bursting-mushroom"
                | "ww.item.wartcap-powder"
                | "ww.item.salamander-blood"
                | "ww.item.galanthus-nivalis"
                | "ww.item.sneezewort"
                | "ww.item.jobberknoll-feather"
                | "ww.item.porcupine-quill"
                | "ww.item.powdered-moonstone"
                | "ww.item.syrup-of-hellebore"
                | "ww.item.reem-blood"
                | "ww.item.fanged-geranium-fangs"
                | "ww.item.lovage"
                | "ww.item.scurvy-grass"
                | "ww.item.peppermint"
                | "ww.item.shrivelfigs"
                | "ww.item.wormwood-infusion"
                | "ww.item.runespoor-eggs"
                | "ww.item.newt-spleen"
                | "ww.item.powdered-dragon-claw"
                | "ww.item.powdered-scarab-beetle"
                | "ww.item.sloth-brain"
                | "ww.item.baruffios-brain-elixir"
                | "ww.item.beautification-potion"
        ) && shop.stock(&product.item).is_none()
        {
            shop.define_product(
                product.item.clone(),
                product.stock,
                product.base_unit_price,
                product.modifiers,
            )?;
        }
    }
    Ok(())
}

pub(super) fn apply_academy_experience_upgrade(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    let supported_version = campaign
        .ruleset
        .manifest
        .version
        .strip_prefix("1.4-storyforge.")
        .is_some_and(|suffix| {
            !suffix.starts_with('0')
                && suffix.bytes().all(|byte| byte.is_ascii_digit())
                && suffix
                    .parse::<u16>()
                    .is_ok_and(|number| (27..=242).contains(&number))
        });
    if campaign.manifest.id != "academy-demo"
        || !supported_version
        || !state.scene_history.iter().any(|scene| scene.as_str() == "academy.scene.duel-victory")
        || !state.event_log.iter().any(|event| matches!(
            event, GameEvent::SceneChoiceResolved { choice_id } if choice_id == "victory-continue"
        ))
    {
        return Ok(());
    }
    let Some(previous) = state.total_experience() else {
        return Ok(());
    };
    let reward = ContentId::new("academy.xp.brass-seal")?;
    if state.claimed_experience_awards.contains(&reward) {
        return Ok(());
    }
    let catalog = &campaign.ruleset.catalog;
    let Ok(award) = catalog.experience.plan_award(&reward, previous) else {
        return Ok(());
    };
    let event = GameEvent::ExperienceAwarded(award);
    storyforge_core::apply_events_with_magic_rules(
        state,
        std::slice::from_ref(&event),
        &InventoryRules::default(),
        &LootRules::default(),
        catalog,
        &MagicRules::default(),
    );
    state.event_log.push(event);
    Ok(())
}
