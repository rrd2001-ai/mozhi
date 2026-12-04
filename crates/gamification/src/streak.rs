//! Streak computation on local calendar dates (the user's timezone).

use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streak {
    pub current: i32,
    pub longest: i32,
    pub last_goal_date: Option<NaiveDate>,
    pub freezes_available: i16,
}

/// Apply "daily goal met on `today`". Idempotent for the same date.
/// A single missed day is bridged by a streak freeze if one is available.
pub fn on_goal_met(s: Streak, today: NaiveDate) -> Streak {
    let mut out = s;
    match s.last_goal_date {
        Some(last) if last == today => return s,
        Some(last) if last.succ_opt() == Some(today) => out.current += 1,
        Some(last) if last + chrono::Days::new(2) == today && s.freezes_available > 0 => {
            out.current += 1;
            out.freezes_available -= 1;
        }
        _ => out.current = 1,
    }
    out.last_goal_date = Some(today);
    out.longest = out.longest.max(out.current);
    out
}

/// Streak as displayed on `today`: zero if the chain is already broken.
pub fn displayed(s: Streak, today: NaiveDate) -> i32 {
    match s.last_goal_date {
        Some(last) if last == today || last.succ_opt() == Some(today) => s.current,
        Some(last) if last + chrono::Days::new(2) == today && s.freezes_available > 0 => s.current,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn empty() -> Streak {
        Streak {
            current: 0,
            longest: 0,
            last_goal_date: None,
            freezes_available: 0,
        }
    }

    #[test]
    fn consecutive_days_extend() {
        let s = on_goal_met(on_goal_met(on_goal_met(empty(), d(1)), d(2)), d(3));
        assert_eq!(s.current, 3);
        assert_eq!(s.longest, 3);
    }

    #[test]
    fn same_day_is_idempotent() {
        let s = on_goal_met(on_goal_met(empty(), d(1)), d(1));
        assert_eq!(s.current, 1);
    }

    #[test]
    fn gap_resets_but_keeps_longest() {
        let s = on_goal_met(on_goal_met(on_goal_met(empty(), d(1)), d(2)), d(5));
        assert_eq!(s.current, 1);
        assert_eq!(s.longest, 2);
    }

    #[test]
    fn freeze_bridges_one_day() {
        let mut s = on_goal_met(empty(), d(1));
        s.freezes_available = 1;
        let s = on_goal_met(s, d(3));
        assert_eq!(s.current, 2);
        assert_eq!(s.freezes_available, 0);
    }

    #[test]
    fn display_drops_to_zero_after_missed_day() {
        let s = on_goal_met(empty(), d(1));
        assert_eq!(displayed(s, d(2)), 1);
        assert_eq!(displayed(s, d(3)), 0);
    }
}
