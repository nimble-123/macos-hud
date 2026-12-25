//! Activity calendar: levels, month labels and totals for the drawn weeks.

use hud_display::calendar::{Levels, longest_streak};
use hud_domain::activity::ActivityCalendar;
use jiff::ToSpan;
use jiff::civil::Date;

/// One cell of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Day {
    pub(crate) date: Date,
    /// Events on that day.
    pub(crate) count: u64,
    /// 0 to 4, compared with the other shown days.
    pub(crate) level: u8,
}

/// What the calendar shows, for the newest `weeks` weeks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Calendar {
    /// Starting on a Monday.
    pub(crate) days: Vec<Day>,
    /// Weeks shown.
    pub(crate) weeks: usize,
    /// Column and number (1 to 12) of each month that begins in the range.
    pub(crate) months: Vec<(usize, i8)>,
    pub(crate) total: u64,
    pub(crate) active_days: usize,
    pub(crate) longest_streak: usize,
}

/// A month name needs this many columns, so closer ones are left out.
const MONTH_COLUMNS: usize = 3;

impl Calendar {
    /// The newest `max_weeks` weeks of `source`; `None` without any activity.
    pub(crate) fn new(source: &ActivityCalendar, max_weeks: usize) -> Option<Self> {
        let all_weeks = source.days.len().div_ceil(7);
        let weeks = all_weeks.min(max_weeks);
        let skip = all_weeks - weeks;
        let days = source.days.get(skip * 7..)?;
        if days.iter().all(|&day| day == 0) {
            return None;
        }
        let levels = Levels::new(days);
        let first = source
            .first_day
            .checked_add((7 * i64::try_from(skip).unwrap_or(0)).days())
            .unwrap_or(source.first_day);
        Some(Self {
            days: first
                .series(1.day())
                .zip(days)
                .map(|(date, &count)| Day {
                    date,
                    count,
                    level: levels.of(count),
                })
                .collect(),
            weeks,
            months: months(first, weeks),
            total: days.iter().sum(),
            active_days: days.iter().filter(|&&day| day > 0).count(),
            longest_streak: longest_streak(days),
        })
    }
}

/// The month whose first day lies in a week labels that week.
fn months(first: Date, weeks: usize) -> Vec<(usize, i8)> {
    let mut labels: Vec<(usize, i8)> = Vec::new();
    for week in 0..weeks {
        let days = 7 * i64::try_from(week).unwrap_or(0);
        let Ok(monday) = first.checked_add(days.days()) else {
            break;
        };
        let sunday = monday.checked_add(6.days()).unwrap_or(monday);
        let begins = sunday.day() <= 7;
        let fits = labels
            .last()
            .is_none_or(|(column, _)| week - column >= MONTH_COLUMNS);
        if begins && fits && week + 2 <= weeks {
            labels.push((week, sunday.month()));
        }
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(days: Vec<u64>) -> ActivityCalendar {
        ActivityCalendar {
            first_day: jiff::civil::date(2026, 1, 5),
            days,
        }
    }

    #[test]
    fn calendar_without_activity_is_left_out() {
        assert_eq!(Calendar::new(&source(vec![0; 21]), 53), None);
        assert_eq!(Calendar::new(&source(Vec::new()), 53), None);
    }

    #[test]
    fn calendar_totals_cover_only_the_shown_weeks() {
        let mut days = vec![9; 7];
        days.extend([1, 2, 0, 4, 5, 6, 0]);
        let calendar = Calendar::new(&source(days), 1);
        let calendar = calendar.as_ref();
        assert_eq!(calendar.map(|c| c.total), Some(18));
        assert_eq!(calendar.map(|c| c.active_days), Some(5));
        assert_eq!(calendar.map(|c| c.longest_streak), Some(3));
    }

    #[test]
    fn calendar_days_carry_their_date_and_count() {
        let mut days = vec![9; 7];
        days.extend([1, 2, 0, 4]);
        let calendar = Calendar::new(&source(days), 1).expect("BUG: has activity");
        assert_eq!(calendar.days.len(), 4);
        assert_eq!(
            calendar.days[2],
            Day {
                date: jiff::civil::date(2026, 1, 14),
                count: 0,
                level: 0,
            }
        );
        assert_eq!(calendar.days[3].count, 4);
        assert_eq!(calendar.days[3].level, 3);
    }

    #[test]
    fn months_label_the_week_that_holds_their_first_day() {
        let labels = months(jiff::civil::date(2026, 1, 5), 10);
        // February starts on a Sunday, in the week of January 26.
        assert_eq!(labels, [(3, 2), (7, 3)]);
    }
}
