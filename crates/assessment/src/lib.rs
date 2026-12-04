//! Assessment scoring (Phase 2 placement, Phase 5 periodic).
//!
//! Placement is a short staircase: start at A1, move up a band after two
//! correct answers at the current band, stop after two misses at a band.
//! Results are per skill. The overall band only selects the teaching mode;
//! it is never presented as a certificate.

use std::collections::HashMap;

use mozhi_core::{Band, Skill};
use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub struct ItemResult {
    pub skill: Skill,
    pub band: Band,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillResult {
    pub skill: Skill,
    pub band: Band,
    pub score: f32,
    pub items: usize,
}

/// Highest band at which the learner scored >= 0.6 on average, per skill.
pub fn score_by_skill(items: &[ItemResult]) -> Vec<SkillResult> {
    let mut by_skill: HashMap<Skill, Vec<&ItemResult>> = HashMap::new();
    for it in items {
        by_skill.entry(it.skill).or_default().push(it);
    }
    let mut out: Vec<SkillResult> = by_skill
        .into_iter()
        .map(|(skill, its)| {
            let mut band = Band::A1;
            for b in Band::ALL {
                let at: Vec<f32> = its
                    .iter()
                    .filter(|i| i.band == b)
                    .map(|i| i.score)
                    .collect();
                if !at.is_empty() && at.iter().sum::<f32>() / at.len() as f32 >= 0.6 {
                    band = b;
                }
            }
            let score = its.iter().map(|i| i.score).sum::<f32>() / its.len() as f32;
            SkillResult {
                skill,
                band,
                score,
                items: its.len(),
            }
        })
        .collect();
    out.sort_by_key(|r| r.skill.as_str());
    out
}

/// Teaching band: the median of skill bands, rounded down (conservative).
pub fn teaching_band(results: &[SkillResult]) -> Band {
    if results.is_empty() {
        return Band::A1;
    }
    let mut bands: Vec<Band> = results.iter().map(|r| r.band).collect();
    bands.sort();
    bands[(bands.len() - 1) / 2]
}

/// Staircase step: the band of the next placement item, or None to stop.
pub fn next_placement_band(history: &[(Band, bool)]) -> Option<Band> {
    if history.len() >= 20 {
        return None;
    }
    let current = history.last().map(|(b, _)| *b).unwrap_or(Band::A1);
    let at_current: Vec<bool> = history
        .iter()
        .filter(|(b, _)| *b == current)
        .map(|(_, ok)| *ok)
        .collect();
    let misses = at_current.iter().filter(|ok| !**ok).count();
    let hits = at_current.iter().filter(|ok| **ok).count();
    if misses >= 2 {
        return None;
    }
    if hits >= 2 {
        let idx = Band::ALL.iter().position(|b| *b == current)?;
        return Band::ALL.get(idx + 1).copied();
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staircase_moves_up_and_stops() {
        assert_eq!(next_placement_band(&[]), Some(Band::A1));
        assert_eq!(
            next_placement_band(&[(Band::A1, true), (Band::A1, true)]),
            Some(Band::A2)
        );
        assert_eq!(
            next_placement_band(&[
                (Band::A1, true),
                (Band::A1, true),
                (Band::A2, false),
                (Band::A2, false)
            ]),
            None
        );
    }

    #[test]
    fn per_skill_results_and_conservative_overall() {
        let items = [
            ItemResult {
                skill: Skill::Reading,
                band: Band::A1,
                score: 1.0,
            },
            ItemResult {
                skill: Skill::Reading,
                band: Band::A2,
                score: 1.0,
            },
            ItemResult {
                skill: Skill::Reading,
                band: Band::B1,
                score: 0.8,
            },
            ItemResult {
                skill: Skill::Listening,
                band: Band::A1,
                score: 0.4,
            },
            ItemResult {
                skill: Skill::Vocabulary,
                band: Band::A1,
                score: 1.0,
            },
            ItemResult {
                skill: Skill::Vocabulary,
                band: Band::A2,
                score: 0.7,
            },
        ];
        let r = score_by_skill(&items);
        let reading = r.iter().find(|x| x.skill == Skill::Reading).unwrap();
        assert_eq!(reading.band, Band::B1);
        assert_eq!(teaching_band(&r), Band::A2);
    }
}
