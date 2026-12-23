//! Validate authored regional policies and references.

use super::{
    BTreeSet, ContentId, ControlRequirement, FactionRules, RegionAccess, RegionEffectKind,
    RegionRules, RegionalCatalog,
};

impl RegionRules {
    /// Builds and validates the regional catalog against known factions.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid policies, references, or duplicate IDs.
    #[expect(
        clippy::too_many_lines,
        reason = "catalog validation keeps cross-references together"
    )]
    pub fn new(mut catalog: RegionalCatalog, factions: &FactionRules) -> Result<Self, String> {
        let known_faction = |id: &ContentId| factions.factions().any(|faction| &faction.id == id);
        let mut regions = BTreeSet::new();
        let mut locations = BTreeSet::new();
        let mut effects = BTreeSet::new();
        let access_valid = |access: &RegionAccess| {
            let control_valid = match &access.control {
                ControlRequirement::Controlled(id) => known_faction(id),
                _ => true,
            };
            control_valid
                && access.standing.as_ref().is_none_or(|standing| {
                    known_faction(&standing.faction)
                        && -100 <= standing.minimum
                        && standing.minimum <= standing.maximum
                        && standing.maximum <= 100
                })
        };
        for region in &mut catalog.regions {
            let policy = region.policy;
            if !regions.insert(region.id.clone())
                || region.name.trim().is_empty()
                || region.locations.is_empty()
                || region
                    .locations
                    .iter()
                    .any(|id| !locations.insert(id.clone()))
                || policy.minimum_influence >= policy.maximum_influence
                || !(policy.minimum_influence..=policy.maximum_influence)
                    .contains(&policy.minimum_control)
                || policy.required_lead == 0
                || region.initial_influence.is_empty()
                || region.initial_influence.iter().any(|(faction, value)| {
                    !known_faction(faction)
                        || !(policy.minimum_influence..=policy.maximum_influence).contains(value)
                })
            {
                return Err(format!("invalid region `{}`", region.id));
            }
            region.effects.sort_by(|a, b| a.id.cmp(&b.id));
            for effect in &region.effects {
                let valid_kind = match &effect.kind {
                    RegionEffectKind::Skill { amount, .. }
                    | RegionEffectKind::Danger { amount, .. } => {
                        *amount != 0 && (-10..=10).contains(amount)
                    }
                    RegionEffectKind::ShopPrice { basis_points, .. } => {
                        *basis_points != 0 && (-9000..=20000).contains(basis_points)
                    }
                    RegionEffectKind::TravelTime { percent, .. } => {
                        *percent != 0 && (-90..=200).contains(percent)
                    }
                    RegionEffectKind::Permission { .. }
                    | RegionEffectKind::BlockRoute { .. }
                    | RegionEffectKind::Mission { .. } => true,
                };
                if !effects.insert(effect.id.clone())
                    || effect.description.trim().is_empty()
                    || !access_valid(&effect.access)
                    || !valid_kind
                {
                    return Err(format!("invalid regional effect `{}`", effect.id));
                }
            }
        }
        let mut actions = BTreeSet::new();
        let mut tags = BTreeSet::new();
        for action in &catalog.actions {
            let mut changes = BTreeSet::new();
            if !actions.insert(action.id.clone())
                || action.label.trim().is_empty()
                || action.influence.iter().any(|change| {
                    change.amount == 0
                        || !known_faction(&change.faction)
                        || !changes.insert((&change.region, &change.faction))
                        || !catalog.regions.iter().any(|region| {
                            region.id == change.region
                                && region.initial_influence.contains_key(&change.faction)
                        })
                })
            {
                return Err(format!("invalid regional action `{}`", action.id));
            }
            tags.insert(action.source_tag.clone());
        }
        let mut reactions = BTreeSet::new();
        for reaction in &catalog.reactions {
            if !reactions.insert(reaction.id.clone())
                || !tags.contains(&reaction.source_tag)
                || !known_faction(&reaction.faction)
                || reaction.amount == 0
                || !(-200..=200).contains(&reaction.amount)
                || factions.actions().any(|action| action.id == reaction.id)
            {
                return Err(format!("invalid faction reaction `{}`", reaction.id));
            }
        }
        let mut incomes = BTreeSet::new();
        for income in &catalog.incomes {
            if !incomes.insert(income.id.clone())
                || !regions.contains(&income.region)
                || !access_valid(&income.access)
                || income.period_days == 0
                || income.amount <= 0
                || income.cap < income.amount
            {
                return Err(format!("invalid regional income `{}`", income.id));
            }
        }
        let mut assets = BTreeSet::new();
        for asset in &catalog.assets {
            if !assets.insert(asset.id.clone())
                || !regions.contains(&asset.region)
                || !access_valid(&asset.access)
                || asset.route_tags.is_empty()
                || !(-90..=200).contains(&asset.travel_percent)
            {
                return Err(format!("invalid travel asset `{}`", asset.id));
            }
        }
        let mut routes = BTreeSet::new();
        for route in &catalog.routes {
            if !routes.insert(route.route.clone()) || !regions.contains(&route.region) || route.danger > 10
                || route.fallback_route.as_ref() == Some(&route.route)
                || (route.essential && route.fallback_route.is_none()
                    && (route.required_permission.is_some() || catalog.regions.iter().any(|region|
                        region.id == route.region && region.effects.iter().any(|effect| matches!(
                            &effect.kind, RegionEffectKind::BlockRoute { tag } if route.tags.contains(tag)
                        )))))
            {
                return Err(format!("invalid regional route `{}`", route.route));
            }
        }
        for route in &catalog.routes {
            if route
                .fallback_route
                .as_ref()
                .is_some_and(|id| !routes.contains(id))
            {
                return Err(format!("unknown fallback for route `{}`", route.route));
            }
        }
        Ok(Self { catalog })
    }
}
