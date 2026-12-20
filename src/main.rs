use myapp::entity::{todo, user};
use myapp::WelcomeJob;

use axum::{extract::{Path, Query, State, FromRequestParts, Extension}, http::{StatusCode, header, request::Parts}, routing::{delete, get, post}, Json, Router};
use sea_orm::{
    ColumnTrait, QueryFilter,
    ActiveModelTrait, ActiveValue::Set, Database, DatabaseConnection, DbErr, EntityTrait,
    QueryOrder,
};
use serde::{Deserialize, Serialize};
use chrono::Utc;
use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use apalis_redis::RedisStorage;
use std::sync::Arc;
use tokio::sync::Mutex;
use apalis::prelude::TaskSink;

type Queue = Arc<Mutex<RedisStorage<WelcomeJob>>>;

#[derive(Deserialize)]
struct NewUser {
    name: String,
    password: String,
}

#[derive(Deserialize)]
struct NewTodo {
    title: String,
}

#[derive(Deserialize)]
struct LoginBody {
    name: String,
    password: String,
}

#[derive(Serialize)]
struct TokenResponse {
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    user_id: i32,
    exp: usize, // время истечения (unix-секунды), проверяется автоматически
}

fn jwt_secret() -> String {
    std::env::var("JWT_SECRET").expect("JWT_SECRET is not set")
}

struct AuthUser {
    id: i32,
}

impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;

        let key = DecodingKey::from_secret(jwt_secret().as_bytes())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let data = decode::<Claims>(token, &key, &Validation::default())
            .map_err(|_| StatusCode::UNAUTHORIZED)?;

        Ok(AuthUser { id: data.claims.user_id })
    }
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
    std::env::var("JWT_SECRET")?;
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;

    // создаёт таблицы по сущностям; "myapp" — имя вашего пакета
    db.get_schema_registry("myapp::entity::*").sync(&db).await?;

    let conn = apalis_redis::connect(std::env::var("REDIS_URL")?).await?;
    let queue: Queue = Arc::new(Mutex::new(RedisStorage::new(conn))); 

    let app = Router::new()
        .route("/register", post(create_user))
        .route("/login", post(login))
        .route("/users", get(list_users))
        .route("/todos", get(list).post(create))
        .route("/todos/{id}", delete(remove).put(update))
        .with_state(db)
        .layer(Extension(queue));

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn create_user(
    State(db): State<DatabaseConnection>,
    Extension(queue): Extension<Queue>,
    Json(new): Json<NewUser>,
) -> Result<(StatusCode, Json<user::Model>), StatusCode> {
    let hash = Argon2::default()
    .hash_password(new.password.as_bytes())
    .map_err(|e| {
        eprintln!("hash error: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .to_string();

    let created = user::ActiveModel {
        name: Set(new.name),
        password_hash: Set(Some(hash)),
        ..Default::default()
    }
    .insert(&db)
    .await
    .map_err(internal)?;

    if let Err(e) = queue
        .lock()
        .await
        .push(WelcomeJob { user_id: created.id })
        .await
    {
        eprintln!("queue error: {e:?}");
    }

    Ok((StatusCode::CREATED, Json(created)))
}

async fn login(
    State(db): State<DatabaseConnection>,
    Json(body): Json<LoginBody>,
) -> Result<Json<TokenResponse>, StatusCode> {
    let user = user::Entity::find()
        .filter(user::Column::Name.eq(body.name))
        .one(&db)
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
        exp: (Utc::now() + chrono::Duration::hours(24)).timestamp() as usize,
    };
    let key = EncodingKey::from_secret(jwt_secret().as_bytes())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let token = encode(&Header::default(), &claims, &key)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(TokenResponse { token }))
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
    auth: AuthUser,
    Json(new): Json<NewTodo>,
) -> Result<(StatusCode, Json<todo::Model>), StatusCode> {
    let now = Utc::now();
    todo::ActiveModel {
        title: Set(new.title),
        user_id: Set(Some(auth.id)),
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
    auth: AuthUser,
    Path(id): Path<i32>,
    Json(body): Json<UpdateTodo>,
) -> Result<Json<todo::Model>, StatusCode> {
    let model = todo::Entity::find_by_id(id)
        .one(&db)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if model.user_id != Some(auth.id) {
        return Err(StatusCode::FORBIDDEN);
    }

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
    auth: AuthUser,
    Path(id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    let model = todo::Entity::find_by_id(id)
        .one(&db)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if model.user_id != Some(auth.id) {
        return Err(StatusCode::FORBIDDEN);
    }

    todo::Entity::delete_by_id(id)
        .exec(&db)
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

fn internal(err: DbErr) -> StatusCode {
    eprintln!("database error: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}