//! Language registry and learning directions.

use mozhi_core::{Direction, Error, LanguageCode};
use serde::Serialize;
use sqlx::{FromRow, PgPool};

#[derive(Debug, Clone, Serialize)]
pub struct Language {
    pub code: LanguageCode,
    pub english_name: String,
    pub native_name: String,
    pub script: String,
}

#[derive(FromRow)]
struct LanguageRow {
    code: String,
    english_name: String,
    native_name: String,
    script: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectionInfo {
    pub source: LanguageCode,
    pub target: LanguageCode,
    /// True when the target course has published lessons localized in the
    /// source language. All 12 are selectable; this tells clients whether
    /// content is ready.
    pub content_available: bool,
}

pub async fn list(pool: &PgPool) -> Result<Vec<Language>, Error> {
    let rows: Vec<LanguageRow> = sqlx::query_as(
        "SELECT code, english_name, native_name, script
         FROM languages WHERE is_enabled ORDER BY sort_order",
    )
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    rows.into_iter()
        .map(|r| {
            Ok(Language {
                code: r.code.parse()?,
                english_name: r.english_name,
                native_name: r.native_name,
                script: r.script,
            })
        })
        .collect()
}

pub async fn directions(pool: &PgPool) -> Result<Vec<DirectionInfo>, Error> {
    let rows: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT d.source_language, d.target_language,
                COALESCE(bool_or(c.lessons_localized > 0), false)
         FROM learning_directions d
         LEFT JOIN direction_content_coverage c
                ON c.source_language = d.source_language AND c.target_language = d.target_language
         WHERE d.is_enabled
         GROUP BY d.source_language, d.target_language
         ORDER BY d.source_language, d.target_language",
    )
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    rows.into_iter()
        .map(|(s, t, available)| {
            Ok(DirectionInfo {
                source: s.parse()?,
                target: t.parse()?,
                content_available: available,
            })
        })
        .collect()
}

/// Ensure the direction exists and is enabled in the registry.
pub async fn ensure_enabled(pool: &PgPool, d: Direction) -> Result<(), Error> {
    let enabled: Option<bool> = sqlx::query_scalar(
        "SELECT is_enabled FROM learning_directions WHERE source_language = $1 AND target_language = $2",
    )
    .bind(d.source().as_str())
    .bind(d.target().as_str())
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?;
    match enabled {
        Some(true) => Ok(()),
        _ => Err(Error::Validation(format!(
            "learning {} through {} is not available",
            d.target().english_name(),
            d.source().english_name()
        ))),
    }
}
