mod entity;

use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{delete, get}, Json, Router};
use entity::{todo, user};
use sea_orm::{
    ColumnTrait, QueryFilter,
    ActiveModelTrait, ActiveValue::Set, Database, DatabaseConnection, DbErr, EntityTrait,
    QueryOrder,
};
use serde::Deserialize;
use chrono::Utc;

#[derive(Deserialize)]
struct NewUser {
    name: String,
}

#[derive(Deserialize)]
struct NewTodo {
    title: String,
    user_id: i32,
}

#[derive(Deserialize)]
struct ListParams {
    user_id: Option<i32>,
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
        .route("/users", get(list_users).post(create_user))
        .route("/todos", get(list).post(create))
        .route("/todos/{id}", delete(remove).put(update))
        .with_state(db);

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn create_user(
    State(db): State<DatabaseConnection>,
    Json(new): Json<NewUser>,
) -> Result<(StatusCode, Json<user::Model>), StatusCode> {
    user::ActiveModel {
        name: Set(new.name),
        ..Default::default()
    }
    .insert(&db)
    .await
    .map(|m| (StatusCode::CREATED, Json(m)))
    .map_err(internal)
}

async fn list_users(
    State(db): State<DatabaseConnection>,
) -> Result<Json<Vec<user::Model>>, StatusCode> {
    user::Entity::find()
        .order_by_asc(user::Column::Id)
        .all(&db)
        .await
        .map(Json)
        .map_err(internal)
}

async fn list(
    State(db): State<DatabaseConnection>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<todo::Model>>, StatusCode> {
    let mut query = todo::Entity::find().order_by_asc(todo::Column::Id);

    if let Some(user_id) = params.user_id {
        query = query.filter(todo::Column::UserId.eq(user_id));
    }

    query.all(&db).await.map(Json).map_err(internal)
}

async fn create(
    State(db): State<DatabaseConnection>,
    Json(new): Json<NewTodo>,
) -> Result<(StatusCode, Json<todo::Model>), StatusCode> {
    let user = user::Entity::find_by_id(new.user_id)
        .one(&db)
        .await
        .map_err(internal)?;
    if user.is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let now = Utc::now();
    todo::ActiveModel {
        title: Set(new.title),
        user_id: Set(Some(new.user_id)),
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