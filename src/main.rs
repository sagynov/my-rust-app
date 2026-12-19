mod entity;

use axum::{extract::{Path, State}, http::StatusCode, routing::{delete, get}, Json, Router};
use entity::todo;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, Database, DatabaseConnection, DbErr, EntityTrait,
    QueryOrder,
};
use serde::Deserialize;
use chrono::Utc;

#[derive(Deserialize)]
struct NewTodo {
    title: String,
}

#[derive(Deserialize)]
struct UpdateTodo {
    title: Option<String>,
    done: Option<bool>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;

    // создаёт таблицы по сущностям; "myapp" — имя вашего пакета
    db.get_schema_registry("myapp::entity::*").sync(&db).await?;

    let app = Router::new()
        .route("/todos", get(list).post(create))
        .route("/todos/{id}", delete(remove).put(update))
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
    let now = Utc::now();
    todo::ActiveModel {
        title: Set(new.title),
        done: Set(false),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(&db)
    .await
    .map(|model| (StatusCode::CREATED, Json(model)))
    .map_err(internal)
}

async fn update(
    State(db): State<DatabaseConnection>,
    Path(id): Path<i32>,
    Json(body): Json<UpdateTodo>,
) -> Result<Json<todo::Model>, StatusCode> {
    let model = todo::Entity::find_by_id(id)
        .one(&db)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let mut active: todo::ActiveModel = model.into();
    if let Some(title) = body.title {
        active.title = Set(title);
    }
    if let Some(done) = body.done {
        active.done = Set(done);
    }
    active.updated_at = Set(Some(Utc::now()));

    active.update(&db).await.map(Json).map_err(internal)
}

async fn remove(
    State(db): State<DatabaseConnection>,
    Path(id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    let result = todo::Entity::delete_by_id(id)
        .exec(&db)
        .await
        .map_err(internal)?;

    if result.rows_affected == 0 {
        Err(StatusCode::NOT_FOUND)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

fn internal(err: DbErr) -> StatusCode {
    eprintln!("database error: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}