//! Регистрация, логин и JWT-аутентификация.

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, header, request::Parts},
};
use chrono::Utc;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};

use super::{AppState, internal};
use crate::{WelcomeJob, entity::user};
use apalis::prelude::TaskSink;

const TOKEN_TTL_HOURS: i64 = 24;

#[derive(Deserialize)]
pub struct Credentials {
    name: String,
    password: String,
}

#[derive(Serialize)]
pub struct TokenResponse {
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    user_id: i32,
    /// Время истечения (unix-секунды), проверяется автоматически.
    exp: usize,
}

/// Экстрактор: требует заголовок `Authorization: Bearer <jwt>`.
pub struct AuthUser {
    pub id: i32,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;

        let key = DecodingKey::from_secret(state.jwt_secret.as_bytes())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let data = decode::<Claims>(token, &key, &Validation::default())
            .map_err(|_| StatusCode::UNAUTHORIZED)?;

        Ok(AuthUser {
            id: data.claims.user_id,
        })
    }
}

pub async fn register(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<(StatusCode, Json<user::Model>), StatusCode> {
    let hash = Argon2::default()
        .hash_password(body.password.as_bytes())
        .map_err(|e| {
            eprintln!("hash error: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .to_string();

    let created = user::ActiveModel {
        name: Set(body.name),
        password_hash: Set(Some(hash)),
        ..Default::default()
    }
    .insert(&state.db)
    .await
    .map_err(internal)?;

    // Ошибка очереди не должна ломать регистрацию — только логируем.
    if let Err(e) = state
        .queue
        .lock()
        .await
        .push(WelcomeJob {
            user_id: created.id,
            name: created.name.clone(),
        })
        .await
    {
        eprintln!("queue error: {e:?}");
    }

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<Json<TokenResponse>, StatusCode> {
    let user = user::Entity::find()
        .filter(user::Column::Name.eq(body.name))
        .one(&state.db)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let hash = user.password_hash.ok_or(StatusCode::UNAUTHORIZED)?;
    let parsed = PasswordHash::new(&hash).map_err(|_| StatusCode::UNAUTHORIZED)?;
    Argon2::default()
        .verify_password(body.password.as_bytes(), &parsed)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let claims = Claims {
        user_id: user.id,
        exp: (Utc::now() + chrono::Duration::hours(TOKEN_TTL_HOURS)).timestamp() as usize,
    };
    let key = EncodingKey::from_secret(state.jwt_secret.as_bytes())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let token =
        encode(&Header::default(), &claims, &key).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(TokenResponse { token }))
}
