//! Synchronize regional income with the world clock.

use super::{ContentId, GameState, IncomeState, RegionEvent, RegionIncome, RegionRules};

impl RegionRules {
    pub(super) fn income(&self, id: &ContentId) -> Option<&RegionIncome> {
        self.catalog.incomes.iter().find(|entry| &entry.id == id)
    }

    pub(super) fn income_sync(
        &self,
        state: &GameState,
        income: &RegionIncome,
    ) -> Result<Option<RegionEvent>, String> {
        let day = state
            .world
            .as_ref()
            .ok_or("regional income requires a world clock")?
            .clock
            .total_minutes
            / 1440;
        let active = self.has_access(state, &income.region, &income.access);
        let previous = state.regions.incomes.get(&income.id).cloned();
        let mut current = previous.clone().unwrap_or(IncomeState {
            last_day: 0,
            unclaimed: 0,
            active,
        });
        if current.last_day > day || !(0..=income.cap).contains(&current.unclaimed) {
            return Err("invalid saved regional income".into());
        }
        if current.active {
            let periods = (day - current.last_day) / u64::from(income.period_days);
            let earned = i128::from(income.amount) * i128::from(periods);
            current.unclaimed =
                i64::try_from((i128::from(current.unclaimed) + earned).min(i128::from(income.cap)))
                    .map_err(|_| "regional income overflow")?;
            current.last_day += periods * u64::from(income.period_days);
        }
        if current.active != active || !active {
            current.last_day = day;
            current.active = active;
        }
        let unchanged = previous
            .as_ref()
            .map_or(current.last_day == 0 && current.unclaimed == 0, |old| {
                old == &current
            });
        Ok((!unchanged).then(|| RegionEvent::IncomeSynced {
            source: income.id.clone(),
            previous,
            current,
        }))
    }
}
