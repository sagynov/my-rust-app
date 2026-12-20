use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder,
};
use serde::Deserialize;

use super::{AppState, AuthUser, internal};
use crate::entity::todo;

#[derive(Deserialize)]
pub struct ListParams {
    user_id: Option<i32>,
}

#[derive(Deserialize)]
pub struct NewTodo {
    title: String,
}

#[derive(Deserialize)]
pub struct UpdateTodo {
    title: Option<String>,
    done: Option<bool>,
}

pub async fn list(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<todo::Model>>, StatusCode> {
    let mut query = todo::Entity::find().order_by_asc(todo::Column::Id);
    if let Some(user_id) = params.user_id {
        query = query.filter(todo::Column::UserId.eq(user_id));
    }
    query.all(&state.db).await.map(Json).map_err(internal)
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<NewTodo>,
) -> Result<(StatusCode, Json<todo::Model>), StatusCode> {
    let now = Utc::now();
    todo::ActiveModel {
        title: Set(body.title),
        user_id: Set(Some(auth.id)),
        done: Set(false),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(&state.db)
    .await
    .map(|model| (StatusCode::CREATED, Json(model)))
    .map_err(internal)
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i32>,
    Json(body): Json<UpdateTodo>,
) -> Result<Json<todo::Model>, StatusCode> {
    let model = find_owned(&state.db, id, auth.id).await?;

    let mut active: todo::ActiveModel = model.into();
    if let Some(title) = body.title {
        active.title = Set(title);
    }
    if let Some(done) = body.done {
        active.done = Set(done);
    }
    active.updated_at = Set(Some(Utc::now()));

    active.update(&state.db).await.map(Json).map_err(internal)
}

pub async fn remove(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    find_owned(&state.db, id, auth.id).await?;
    todo::Entity::delete_by_id(id)
        .exec(&state.db)
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Находит todo и проверяет, что он принадлежит пользователю:
/// 404 — если нет, 403 — если чужой.
async fn find_owned(
    db: &DatabaseConnection,
    id: i32,
    user_id: i32,
) -> Result<todo::Model, StatusCode> {
    let model = todo::Entity::find_by_id(id)
        .one(db)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if model.user_id != Some(user_id) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(model)
}
