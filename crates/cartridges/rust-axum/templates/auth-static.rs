//! Authentication with a static bearer token, from the secret `api-token`.

use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;

use crate::api::App;
use crate::error::ApiError;

pub struct Auth {
    token: String,
}

impl Auth {
    pub async fn from_settings() -> Result<Auth, String> {
        let token = crate::setting("API_TOKEN")?;
        if token.len() < 16 {
            return Err("API_TOKEN must have at least 16 characters".to_string());
        }
        Ok(Auth { token })
    }

    async fn accepts(&self, token: &str) -> bool {
        // In constant time: the comparison does not reveal where tokens differ.
        let (a, b) = (self.token.as_bytes(), token.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
    }
}
