mod entity;

use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use entity::todo;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, Database, DatabaseConnection, DbErr, EntityTrait,
    QueryOrder,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct NewTodo {
    title: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;

    // создаёт таблицы по сущностям; "myapp" — имя вашего пакета
    db.get_schema_registry("myapp::entity::*").sync(&db).await?;

    let app = Router::new()
        .route("/todos", get(list).post(create))
        .with_state(db);

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn list(
    State(db): State<DatabaseConnection>,
) -> Result<Json<Vec<todo::Model>>, StatusCode> {
    todo::Entity::find()
        .order_by_asc(todo::Column::Id)
        .all(&db)
        .await
        .map(Json)
        .map_err(internal)
}

async fn create(
    State(db): State<DatabaseConnection>,
    Json(new): Json<NewTodo>,
) -> Result<(StatusCode, Json<todo::Model>), StatusCode> {
    todo::ActiveModel {
        title: Set(new.title),
        ..Default::default()
    }
    .insert(&db)
    .await
    .map(|model| (StatusCode::CREATED, Json(model)))
    .map_err(internal)
}

fn internal(err: DbErr) -> StatusCode {
    eprintln!("database error: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}