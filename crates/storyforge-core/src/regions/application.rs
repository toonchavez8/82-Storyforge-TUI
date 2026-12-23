//! Apply and verify regional events.

use super::{FactionRules, GameState, Money, RegionCommand, RegionEvent, RegionRules};

impl RegionRules {
    pub(super) fn apply_unchecked(
        &self,
        state: &mut GameState,
        event: &RegionEvent,
    ) -> Result<(), String> {
        match event {
            RegionEvent::ActionResolved {
                action,
                influence,
                reactions,
                ..
            } => {
                for change in influence {
                    let initial = &self
                        .region(&change.region)
                        .ok_or("unknown region")?
                        .initial_influence;
                    state
                        .regions
                        .influence
                        .entry(change.region.clone())
                        .or_insert_with(|| initial.clone())
                        .insert(change.faction.clone(), change.current);
                }
                for reaction in reactions {
                    FactionRules::apply(state, reaction);
                }
                state.regions.completed.insert(action.clone());
            }
            RegionEvent::IncomeSynced {
                source, current, ..
            } => {
                state
                    .regions
                    .incomes
                    .insert(source.clone(), current.clone());
            }
            RegionEvent::IncomeClaimed { source, amount } => {
                let next = state
                    .money
                    .checked_add(Money::new(*amount).map_err(|error| error.to_string())?)
                    .map_err(|error| error.to_string())?;
                state
                    .regions
                    .incomes
                    .get_mut(source)
                    .ok_or("missing income cursor")?
                    .unclaimed = 0;
                state.money = next;
            }
            RegionEvent::AssetGranted { asset } => {
                state.regions.assets.insert(asset.clone());
            }
        }
        Ok(())
    }

    pub(crate) fn sync(&self, state: &GameState) -> Result<Vec<RegionEvent>, String> {
        let mut events = Vec::new();
        for income in &self.catalog.incomes {
            if let Some(event) = self.income_sync(state, income)? {
                events.push(event);
            }
        }
        Ok(events)
    }

    /// Plans a regional command, including income accrued before eligibility changes.
    ///
    /// # Errors
    /// Returns the reason the requested action is unavailable.
    pub fn plan(
        &self,
        state: &GameState,
        factions: &FactionRules,
        command: &RegionCommand,
    ) -> Result<Vec<RegionEvent>, String> {
        let mut projected = state.clone();
        let mut events = self.sync(&projected)?;
        for event in &events {
            self.apply_unchecked(&mut projected, event)?;
        }
        let event = match command {
            RegionCommand::ApplyAction { action } => {
                self.action_event(&projected, factions, action)?
            }
            RegionCommand::ClaimIncome { source } => self.claim_event(&projected, source)?,
            RegionCommand::RequestAsset { asset } => self.asset_event(&projected, asset)?,
        };
        self.apply_unchecked(&mut projected, &event)?;
        events.push(event);
        events.extend(self.sync(&projected)?);
        Ok(events)
    }

    pub(crate) fn apply(
        &self,
        state: &mut GameState,
        factions: &FactionRules,
        event: &RegionEvent,
    ) -> bool {
        let expected = match event {
            RegionEvent::ActionResolved { action, .. } => {
                self.action_event(state, factions, action).map(Some)
            }
            RegionEvent::IncomeSynced { source, .. } => self
                .income(source)
                .ok_or_else(|| "unknown income".into())
                .and_then(|income| self.income_sync(state, income)),
            RegionEvent::IncomeClaimed { source, .. } => self.claim_event(state, source).map(Some),
            RegionEvent::AssetGranted { asset } => self.asset_event(state, asset).map(Some),
        };
        expected.as_ref() == Ok(&Some(event.clone())) && self.apply_unchecked(state, event).is_ok()
    }
}
