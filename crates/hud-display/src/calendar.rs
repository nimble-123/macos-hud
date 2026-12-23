//! Grading of the activity calendar.

/// GitHub-style levels: 0 for no activity, then the quartiles of active days.
#[derive(Debug, Clone, Copy)]
pub struct Levels {
    bounds: [u64; 3],
}

impl Levels {
    /// The levels for `days`, the events per day that are shown.
    #[must_use]
    pub fn new(days: &[u64]) -> Self {
        let mut active: Vec<u64> = days.iter().copied().filter(|&day| day > 0).collect();
        active.sort_unstable();
        let bounds = [1, 2, 3].map(|quarter| {
            active
                .get((active.len() * quarter / 4).min(active.len().saturating_sub(1)))
                .copied()
                .unwrap_or(0)
        });
        Self { bounds }
    }

    /// Level 0 to 4 of a day with `count` events.
    #[must_use]
    pub fn of(&self, count: u64) -> u8 {
        match count {
            0 => 0,
            c if c <= self.bounds[0] => 1,
            c if c <= self.bounds[1] => 2,
            c if c <= self.bounds[2] => 3,
            _ => 4,
        }
    }
}

/// Most active days in a row.
#[must_use]
pub fn longest_streak(days: &[u64]) -> usize {
    days.iter()
        .fold((0, 0), |(best, current), &day| {
            let current = if day > 0 { current + 1 } else { 0 };
            (best.max(current), current)
        })
        .0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_split_active_days_into_quartiles() {
        let levels = Levels::new(&[0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(levels.of(0), 0);
        assert_eq!(levels.of(1), 1);
        assert_eq!(levels.of(8), 4);
    }

    #[test]
    fn the_longest_streak_ends_at_a_day_without_activity() {
        assert_eq!(longest_streak(&[1, 2, 0, 4, 5, 6, 0]), 3);
        assert_eq!(longest_streak(&[0, 0]), 0);
    }
}
