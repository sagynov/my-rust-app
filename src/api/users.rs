use axum::{Json, extract::State, http::StatusCode};
use sea_orm::{EntityTrait, QueryOrder};

use super::{AppState, internal};
use crate::entity::user;

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<user::Model>>, StatusCode> {
    user::Entity::find()
        .order_by_asc(user::Column::Id)
        .all(&state.db)
        .await
        .map(Json)
        .map_err(internal)
}
