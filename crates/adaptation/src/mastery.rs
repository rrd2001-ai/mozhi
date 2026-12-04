//! Skill mastery update: an exponentially weighted moving average whose step
//! size shrinks as evidence accumulates, so early answers move the estimate
//! quickly and a single slip late on does not.

/// Returns `(mastery, confidence, evidence)` after observing `score` in [0,1].
/// `weight` scales the observation (e.g. 0.5 for an easy exercise, 1.5 for an
/// assessment item).
pub fn update(mastery: f32, evidence: i32, score: f32, weight: f32) -> (f32, f32, i32) {
    let score = score.clamp(0.0, 1.0);
    let evidence = evidence.saturating_add(1);
    // Step: 1/n for the first few observations, floored at 0.08.
    let alpha = ((1.0 / evidence as f32) * weight).clamp(0.08, 1.0);
    let mastery = (mastery + alpha * (score - mastery)).clamp(0.0, 1.0);
    // Confidence saturates around 30 observations.
    let confidence = 1.0 - (-(evidence as f32) / 10.0).exp();
    (mastery, confidence, evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_observation_sets_estimate() {
        let (m, _, n) = update(0.0, 0, 1.0, 1.0);
        assert!((m - 1.0).abs() < 1e-6);
        assert_eq!(n, 1);
    }

    #[test]
    fn late_slip_moves_little() {
        let (m, c, _) = update(0.9, 50, 0.0, 1.0);
        assert!(m > 0.8);
        assert!(c > 0.99);
    }

    #[test]
    fn stays_in_range() {
        let (m, c, _) = update(0.5, 3, 7.0, 3.0);
        assert!((0.0..=1.0).contains(&m) && (0.0..=1.0).contains(&c));
    }
}
