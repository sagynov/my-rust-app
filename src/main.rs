//! HTTP-сервер (API).

use std::sync::Arc;

use apalis_redis::RedisStorage;
use myapp::api::{self, AppState};
use sea_orm::Database;
use tokio::sync::Mutex;
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    let jwt_secret: Arc<str> = std::env::var("JWT_SECRET")
        .map_err(|_| "JWT_SECRET is not set")?
        .into();
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;

    // Создаёт/обновляет таблицы по сущностям из src/entity ("myapp" — имя пакета).
    db.get_schema_registry("myapp::entity::*").sync(&db).await?;

    let conn = apalis_redis::connect(std::env::var("REDIS_URL")?).await?;
    let queue = Arc::new(Mutex::new(RedisStorage::new(conn)));

    let mut app = api::router(AppState {
        db,
        queue,
        jwt_secret,
    });

    // Собранный фронтенд (frontend/dist) раздаётся с того же origin, поэтому CORS не нужен.
    // Без STATIC_DIR сервер отдаёт только API (при разработке фронт крутится в Vite).
    if let Ok(dir) = std::env::var("STATIC_DIR") {
        println!("serving static files from {dir}");
        app = app.fallback_service(ServeDir::new(dir));
    }

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
