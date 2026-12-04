use std::sync::Arc;

use mozhi_ai_tutor::LanguageModel;
use mozhi_auth::TokenIssuer;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub tokens: TokenIssuer,
    pub tutor: Arc<dyn LanguageModel>,
}
