# myapp

> ⚠️ **Это тестовый экспериментальный проект для изучения Rust.**
> Он не предназначен для продакшена: код пишется в учебных целях, структура и API
> могут меняться в любой момент, а часть вещей сделана намеренно просто.

Небольшой Todo-API на Rust (edition 2024): регистрация пользователей, JWT-аутентификация,
CRUD задач, фоновые задачи через Redis, cron-очистка и Telegram-бот для администратора.

## Что здесь изучается

- **axum 0.8**: HTTP-сервер, роутинг, экстракторы, общее состояние (`State`)
- **SeaORM 2** + Postgres: сущности и автоматическая синхронизация схемы
- **apalis 1.5**: очередь задач в Redis и cron-задачи
- **argon2**: хеширование паролей
- **jsonwebtoken**: JWT-токены
- **teloxide 0.17**: Telegram-бот
- **tokio**: асинхронный рантайм
- Несколько бинарей в одном крейте, Docker и docker-compose

## Структура

```
src/
  main.rs        HTTP-сервер (бинарь myapp)
  lib.rs         общая библиотека для всех бинарей
  api/           хендлеры: auth, users, todos
  entity/        модели SeaORM
  jobs.rs        типы фоновых задач
  telegram.rs    общие функции для Telegram
  bin/
    worker.rs    обработчик очереди: уведомление админу о регистрации
    bot.rs       Telegram-бот: /users, /delete <id>
    cleanup.rs   cron раз в час удаляет выполненные todo
frontend/        фронтенд на Alpine.js + Vite
```

## Запуск

Нужны Postgres и Redis.

```sh
cp .env.example .env       # заполните значения
cargo run                  # API на 127.0.0.1:3000
cargo run --bin worker     # обработчик очереди
cargo run --bin cleanup    # cron-очистка
cargo run --bin bot        # Telegram-бот
cd frontend && npm install && npm run dev   # фронтенд, /api проксируется на :3000
```

Переменные окружения:

| Переменная       | Для чего                                   |
|------------------|--------------------------------------------|
| `DATABASE_URL`   | Postgres (API, bot, cleanup)               |
| `REDIS_URL`      | Redis (API, worker)                        |
| `JWT_SECRET`     | подпись JWT (API)                          |
| `BIND_ADDR`      | адрес сервера, по умолчанию `127.0.0.1:3000` |
| `STATIC_DIR`     | папка со сборкой фронтенда (в Docker задана) |
| `TELOXIDE_TOKEN` | токен бота от BotFather (worker, bot)      |
| `ADMIN_CHAT_ID`  | чат администратора (worker, bot)           |

Таблицы создаются автоматически при старте API, миграций нет.

### Docker

```sh
docker build -t myapp .
docker run myapp           # API
docker run myapp worker    # любой другой бинарь
```

`docker-compose.yml` поднимает api, worker, bot и cleanup (Postgres и Redis — отдельно).

## API

Все пути — под префиксом `/api` (например, `POST /api/register`). Остальные пути
отдают собранный фронтенд, если задан `STATIC_DIR`.

| Метод  | Путь          | Auth   | Описание                          |
|--------|---------------|--------|-----------------------------------|
| POST   | `/register`   | —      | `{name, password}` → пользователь |
| POST   | `/login`      | —      | `{name, password}` → `{token}`    |
| GET    | `/users`      | —      | список пользователей              |
| GET    | `/todos`      | —      | список, фильтр `?user_id=`        |
| POST   | `/todos`      | Bearer | `{title}` → новый todo            |
| PUT    | `/todos/{id}` | Bearer | `{title?, done?}`, только владелец |
| DELETE | `/todos/{id}` | Bearer | только владелец                   |

Пример:

```sh
curl -X POST localhost:3000/api/register -H 'Content-Type: application/json' \
  -d '{"name":"alice","password":"secret"}'

TOKEN=$(curl -s -X POST localhost:3000/api/login -H 'Content-Type: application/json' \
  -d '{"name":"alice","password":"secret"}' | jq -r .token)

curl -X POST localhost:3000/api/todos -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"title":"выучить Rust"}'
```

## Известные ограничения

- Повторная регистрация с тем же именем возвращает 500 вместо 409.
- `GET /users` и `GET /todos` доступны без аутентификации.
- Логирование через `println!`, без `tracing`.
- Тестов пока нет.

Подробности для разработчиков и AI-агентов — в [AGENTS.md](AGENTS.md).
