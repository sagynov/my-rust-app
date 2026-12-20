//! HTTP API: роутер и общее состояние.

mod auth;
mod todos;
mod users;

use std::sync::Arc;

use apalis_redis::RedisStorage;
use axum::{
    Router,
    http::StatusCode,
    routing::{get, post, put},
};
use sea_orm::{DatabaseConnection, DbErr};
use tokio::sync::Mutex;

use crate::WelcomeJob;

pub use auth::AuthUser;

/// `push` в apalis требует `&mut self`, поэтому хранилище под мьютексом.
pub type Queue = Arc<Mutex<RedisStorage<WelcomeJob>>>;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub queue: Queue,
    pub jwt_secret: Arc<str>,
}

/// Все маршруты API под префиксом `/api`: корень остаётся за статикой фронтенда.
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/register", post(auth::register))
        .route("/login", post(auth::login))
        .route("/users", get(users::list))
        .route("/todos", get(todos::list).post(todos::create))
        .route("/todos/{id}", put(todos::update).delete(todos::remove));

    Router::new().nest("/api", api).with_state(state)
}

/// Логирует ошибку БД и превращает её в 500.
fn internal(err: DbErr) -> StatusCode {
    eprintln!("database error: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}
