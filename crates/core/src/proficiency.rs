use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::Error;

/// Independent skill dimensions tracked for every learning path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Speaking,
    Listening,
    Reading,
    Writing,
    Vocabulary,
    Grammar,
    Pronunciation,
}

impl Skill {
    pub const ALL: [Skill; 7] = [
        Self::Speaking,
        Self::Listening,
        Self::Reading,
        Self::Writing,
        Self::Vocabulary,
        Self::Grammar,
        Self::Pronunciation,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Speaking => "speaking",
            Self::Listening => "listening",
            Self::Reading => "reading",
            Self::Writing => "writing",
            Self::Vocabulary => "vocabulary",
            Self::Grammar => "grammar",
            Self::Pronunciation => "pronunciation",
        }
    }
}

impl FromStr for Skill {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Skill::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| Error::Validation(format!("unknown skill '{s}'")))
    }
}

/// CEFR-style band. Used as a *teaching mode* selector, not a certificate.
/// For Hindi, Tamil and Telugu the band is mapped from language-specific rubrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Band {
    A1,
    A2,
    B1,
    B2,
    C1,
    C2,
}

/// How much familiar-language support the tutor and lessons give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeachingMode {
    /// A1–A2: explanations and translations in the teaching language.
    HighSupport,
    /// B1–B2: mostly target language; familiar language for hard concepts.
    Balanced,
    /// C1–C2: target-language immersion.
    Immersion,
}

impl Band {
    pub const ALL: [Band; 6] = [Self::A1, Self::A2, Self::B1, Self::B2, Self::C1, Self::C2];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A1 => "A1",
            Self::A2 => "A2",
            Self::B1 => "B1",
            Self::B2 => "B2",
            Self::C1 => "C1",
            Self::C2 => "C2",
        }
    }

    pub fn teaching_mode(self) -> TeachingMode {
        match self {
            Self::A1 | Self::A2 => TeachingMode::HighSupport,
            Self::B1 | Self::B2 => TeachingMode::Balanced,
            Self::C1 | Self::C2 => TeachingMode::Immersion,
        }
    }

    /// Target share (0–1) of tutor output written in the target language.
    pub fn target_language_ratio(self) -> f32 {
        match self {
            Self::A1 => 0.3,
            Self::A2 => 0.45,
            Self::B1 => 0.65,
            Self::B2 => 0.8,
            Self::C1 => 0.92,
            Self::C2 => 1.0,
        }
    }
}

impl fmt::Display for Band {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Band {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Band::ALL
            .into_iter()
            .find(|b| b.as_str() == s)
            .ok_or_else(|| Error::Validation(format!("unknown band '{s}'")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immersion_increases_with_band() {
        let ratios: Vec<f32> = Band::ALL
            .iter()
            .map(|b| b.target_language_ratio())
            .collect();
        assert!(ratios.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn parses() {
        assert_eq!("B2".parse::<Band>().unwrap(), Band::B2);
        assert_eq!("grammar".parse::<Skill>().unwrap(), Skill::Grammar);
    }
}
