//! Spaced repetition (SM-2 variant) matching the `spaced_repetition` table.

use chrono::{DateTime, Duration, Utc};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReviewState {
    pub ease_factor: f32,
    pub interval_days: f32,
    pub repetitions: i32,
    pub lapses: i32,
}

impl Default for ReviewState {
    fn default() -> Self {
        Self {
            ease_factor: 2.5,
            interval_days: 0.0,
            repetitions: 0,
            lapses: 0,
        }
    }
}

/// Recall quality, mapped from exercise outcome rather than self-rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recall {
    /// Wrong answer.
    Forgot,
    /// Correct after a hint or slowly.
    Hard,
    /// Correct.
    Good,
    /// Correct and fast.
    Easy,
}

impl Recall {
    fn quality(self) -> f32 {
        match self {
            Recall::Forgot => 1.0,
            Recall::Hard => 3.0,
            Recall::Good => 4.0,
            Recall::Easy => 5.0,
        }
    }
}

pub fn review(
    state: ReviewState,
    recall: Recall,
    now: DateTime<Utc>,
) -> (ReviewState, DateTime<Utc>) {
    let q = recall.quality();
    let mut s = state;
    s.ease_factor = (s.ease_factor + (0.1 - (5.0 - q) * (0.08 + (5.0 - q) * 0.02))).max(1.3);

    if recall == Recall::Forgot {
        s.repetitions = 0;
        s.lapses += 1;
        // Relearn within the same session window: 10 minutes.
        s.interval_days = 10.0 / (24.0 * 60.0);
    } else {
        s.repetitions += 1;
        s.interval_days = match s.repetitions {
            1 => 1.0,
            2 => {
                if recall == Recall::Easy {
                    4.0
                } else {
                    3.0
                }
            }
            _ => {
                let factor = if recall == Recall::Hard {
                    1.2
                } else {
                    s.ease_factor
                };
                (state.interval_days.max(1.0) * factor).min(365.0)
            }
        };
    }
    let due = now + Duration::seconds((s.interval_days * 86_400.0) as i64);
    (s, due)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_grow_with_successful_recall() {
        let now = Utc::now();
        let (s1, _) = review(ReviewState::default(), Recall::Good, now);
        let (s2, _) = review(s1, Recall::Good, now);
        let (s3, _) = review(s2, Recall::Good, now);
        assert_eq!(s1.interval_days, 1.0);
        assert_eq!(s2.interval_days, 3.0);
        assert!(s3.interval_days > s2.interval_days);
    }

    #[test]
    fn forgetting_resets_and_lowers_ease() {
        let now = Utc::now();
        let start = ReviewState {
            ease_factor: 2.5,
            interval_days: 20.0,
            repetitions: 5,
            lapses: 0,
        };
        let (s, due) = review(start, Recall::Forgot, now);
        assert_eq!(s.repetitions, 0);
        assert_eq!(s.lapses, 1);
        assert!(s.ease_factor < 2.5);
        assert!(due - now < Duration::hours(1));
    }

    #[test]
    fn ease_has_floor() {
        let mut s = ReviewState::default();
        for _ in 0..20 {
            s = review(s, Recall::Forgot, Utc::now()).0;
        }
        assert!(s.ease_factor >= 1.3);
    }
}
