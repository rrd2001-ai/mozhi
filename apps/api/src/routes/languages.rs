use crate::extract::Json;
use axum::extract::State;
use serde::Serialize;

use crate::error::ApiResult;
use crate::state::AppState;

#[derive(Serialize)]
pub struct LanguagesResponse {
    languages: Vec<mozhi_languages::Language>,
    directions: Vec<mozhi_languages::DirectionInfo>,
}

/// Public: needed by onboarding before the user has an account.
pub async fn list(State(state): State<AppState>) -> ApiResult<Json<LanguagesResponse>> {
    let (languages, directions) = tokio::try_join!(
        mozhi_languages::list(&state.db),
        mozhi_languages::directions(&state.db),
    )?;
    Ok(Json(LanguagesResponse {
        languages,
        directions,
    }))
}
