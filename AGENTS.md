# AGENTS.md

Инструкции для AI-агентов и разработчиков, работающих с этим репозиторием.

## Что это

Todo-API на Rust (edition 2024): пользователи, JWT-аутентификация, CRUD задач,
фоновые задачи через Redis и cron-очистка.

Стек: **axum 0.8** · **SeaORM 2** (Postgres) · **apalis 1.5** (Redis-очередь и cron) ·
**argon2** (хеши паролей) · **jsonwebtoken** · **teloxide 0.17** (Telegram-бот) · **tokio**.

## Структура

```
src/
  main.rs          бинарь `myapp`: HTTP-сервер (только запуск и конфиг)
  lib.rs           библиотека, общая для всех бинарей
  api/
    mod.rs         AppState, router(), helper internal() для ошибок БД
    auth.rs        /register, /login, экстрактор AuthUser (Bearer JWT)
    users.rs       /users
    todos.rs       /todos CRUD, проверка владельца find_owned()
  entity/          модели SeaORM (todo, user)
  jobs.rs          типы задач очереди (WelcomeJob)
  telegram.rs      admin_chat_id() — общий для worker и bot
  bin/
    worker.rs      бинарь `worker`: WelcomeJob из Redis → сообщение админу в Telegram
    bot.rs         бинарь `bot`: Telegram-команды /users, /delete <id>
    cleanup.rs     бинарь `cleanup`: cron раз в час удаляет todo с done = true
frontend/          фронтенд: Alpine.js + Vite, ходит в API по относительному `/api`
```

## Запуск

Нужны Postgres и Redis. Скопируйте `.env.example` в `.env` и заполните.

```sh
cargo run                  # API на BIND_ADDR (по умолчанию 127.0.0.1:3000)
cargo run --bin worker     # обработчик очереди
cargo run --bin cleanup    # cron-очистка
cargo run --bin bot        # Telegram-бот
cd frontend && npm run dev # Vite; /api проксируется на localhost:3000
```

Переменные окружения: `DATABASE_URL`, `REDIS_URL`, `JWT_SECRET` (обязательны для API),
`BIND_ADDR` и `STATIC_DIR` (необязательны). Если задан `STATIC_DIR`, API раздаёт из этой
папки статику на всех путях вне `/api`. Для `worker` и `bot`: `TELOXIDE_TOKEN` (токен от BotFather)
и `ADMIN_CHAT_ID` (чат админа); `bot` также нужен `DATABASE_URL`.

Docker: `docker build -t myapp .`. Отдельная Node-стадия собирает `frontend/dist`, он
кладётся в `/app/static` (`STATIC_DIR`). В образе четыре бинаря; по умолчанию запускается `myapp`,
другой бинарь — так: `docker run myapp worker`. Стадия `runtime` — те же бинари без
фронтенда (`docker build --target runtime`); из неё собираются worker, bot и cleanup.

Coolify: `docker-compose.yml` (build pack «Docker Compose») поднимает api, worker, bot и
cleanup. Postgres и Redis в compose не входят — они запущены на сервере отдельно.
Домен API задаётся в UI (`SERVICE_FQDN_API_3000`), `JWT_SECRET` Coolify генерирует сам;
вручную заполнить `DATABASE_URL`, `REDIS_URL`, `TELOXIDE_TOKEN` и `ADMIN_CHAT_ID`.
Фронтенд и API живут на одном домене, поэтому CORS не нужен и не настроен.
YAML-якоря (`&`, `*`, `<<`) в compose не использовать: Coolify их не понимает.

## API

Все маршруты смонтированы под `/api` (`Router::nest` в `api::router`): в таблице
пути без префикса, реальный путь — `/api/register` и т. д.

| Метод  | Путь          | Auth   | Описание                                   |
|--------|---------------|--------|--------------------------------------------|
| POST   | `/register`   | —      | `{name, password}` → пользователь, ставит WelcomeJob |
| POST   | `/login`      | —      | `{name, password}` → `{token}` (JWT на 24 ч) |
| GET    | `/users`      | —      | список пользователей                       |
| GET    | `/todos`      | —      | список; фильтр `?user_id=`                  |
| POST   | `/todos`      | Bearer | `{title}` → созданный todo                 |
| PUT    | `/todos/{id}` | Bearer | `{title?, done?}`; только владелец         |
| DELETE | `/todos/{id}` | Bearer | только владелец                            |

## Telegram-бот

Бот отвечает только в чате `ADMIN_CHAT_ID`, сообщения из других чатов игнорирует.

| Команда        | Описание                                            |
|----------------|-----------------------------------------------------|
| `/users`       | список пользователей (`id — name`)                  |
| `/delete <id>` | удаляет пользователя и его todo в одной транзакции  |
| `/help`        | список команд                                       |

Уведомление о регистрации шлёт `worker`, а не API: падение Telegram не влияет на запрос.

## Схема БД

Миграций нет. При старте API вызывает
`db.get_schema_registry("myapp::entity::*").sync(&db)`, и SeaORM сам создаёт и
дополняет таблицы по сущностям из `src/entity/`.

- Новая сущность: файл в `src/entity/` + `pub mod` в `src/entity/mod.rs`.
- Новое обязательное (не `Option`) поле в существующей таблице с данными может
  не синхронизироваться. Делайте его `Option<_>` или задавайте `default_value`.
- Пароль хранится только как argon2-хеш (`password_hash`, `#[serde(skip_serializing)]`).
  Не отдавайте его в ответах.

## Соглашения

- Хендлеры возвращают `Result<_, StatusCode>`. Ошибки БД пропускайте через
  `api::internal`: он логирует ошибку и отдаёт 500.
- Хендлеры получают зависимости через `State<AppState>` (`db`, `queue`, `jwt_secret`).
  Не добавляйте `Extension` и не читайте env внутри хендлеров.
- Защищённый эндпоинт — это хендлер с аргументом `auth: AuthUser`.
- Изменение чужих записей проверяйте через `find_owned` (404 / 403).
- Новый тип фоновой задачи: структура в `src/jobs.rs` (Serialize + Deserialize),
  отдельный `RedisStorage<T>` в API и обработчик в `src/bin/`.
- Ошибка постановки в очередь не должна валить запрос: логируйте и продолжайте.
- Комментарии в коде пишутся на русском.

## Перед коммитом

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo build --all-targets
```

Тестов пока нет. Если добавляете их, кладите интеграционные тесты в `tests/`:
роутер доступен как `myapp::api::router`.

Не коммитьте `.env`.

## Известные ограничения / TODO

- Повторная регистрация с тем же `name` возвращает 500, а не 409.
- `GET /users` и `GET /todos` открыты без аутентификации.
- Логи пишутся через `println!`/`eprintln!`. Кандидат на замену: `tracing`.
- При ошибке отправки в Telegram `worker` возвращает ошибку; повторы — по политике apalis.
