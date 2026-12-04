use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::Error;

/// A supported language. Adding a language means adding a variant here, a row
/// in the `languages` table, and content; directions are derived automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageCode {
    En,
    Hi,
    Ta,
    Te,
}

impl LanguageCode {
    pub const ALL: [LanguageCode; 4] = [Self::En, Self::Hi, Self::Ta, Self::Te];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Hi => "hi",
            Self::Ta => "ta",
            Self::Te => "te",
        }
    }

    pub fn english_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Hi => "Hindi",
            Self::Ta => "Tamil",
            Self::Te => "Telugu",
        }
    }
}

impl fmt::Display for LanguageCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LanguageCode {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "en" => Ok(Self::En),
            "hi" => Ok(Self::Hi),
            "ta" => Ok(Self::Ta),
            "te" => Ok(Self::Te),
            other => Err(Error::Validation(format!(
                "unsupported language code '{other}'"
            ))),
        }
    }
}

/// A directed learning combination: learn `target` through `source`.
/// The constructor guarantees `source != target`, so an invalid direction
/// cannot exist past the API boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Direction {
    source: LanguageCode,
    target: LanguageCode,
}

impl Direction {
    pub fn new(source: LanguageCode, target: LanguageCode) -> Result<Self, Error> {
        if source == target {
            return Err(Error::Validation(
                "source and target language must differ".into(),
            ));
        }
        Ok(Self { source, target })
    }

    pub fn source(self) -> LanguageCode {
        self.source
    }

    pub fn target(self) -> LanguageCode {
        self.target
    }

    /// All directed pairs of distinct languages (12 for 4 languages).
    pub fn all() -> impl Iterator<Item = Direction> {
        LanguageCode::ALL.into_iter().flat_map(|s| {
            LanguageCode::ALL
                .into_iter()
                .filter(move |t| *t != s)
                .map(move |t| Direction {
                    source: s,
                    target: t,
                })
        })
    }
}

impl<'de> Deserialize<'de> for Direction {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            source: LanguageCode,
            target: LanguageCode,
        }
        let raw = Raw::deserialize(d)?;
        Direction::new(raw.source, raw.target).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_twelve_directions() {
        let all: Vec<_> = Direction::all().collect();
        assert_eq!(all.len(), 12);
        assert!(all.iter().all(|d| d.source() != d.target()));
    }

    #[test]
    fn same_language_direction_is_rejected() {
        assert!(Direction::new(LanguageCode::Ta, LanguageCode::Ta).is_err());
    }

    #[test]
    fn codes_round_trip() {
        for code in LanguageCode::ALL {
            assert_eq!(code.as_str().parse::<LanguageCode>().unwrap(), code);
        }
        assert!("fr".parse::<LanguageCode>().is_err());
    }

    #[test]
    fn direction_deserialization_validates() {
        let ok: Direction = serde_json::from_str(r#"{"source":"ta","target":"en"}"#).unwrap();
        assert_eq!(ok.target(), LanguageCode::En);
        assert!(serde_json::from_str::<Direction>(r#"{"source":"hi","target":"hi"}"#).is_err());
    }
}
