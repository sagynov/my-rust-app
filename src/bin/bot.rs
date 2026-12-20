//! Telegram-бот для управления пользователями. Принимает команды только из ADMIN_CHAT_ID.

use myapp::{
    entity::{todo, user},
    telegram::admin_chat_id,
};
use sea_orm::{
    ColumnTrait, Database, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
    TransactionTrait,
};
use teloxide::{prelude::*, types::ChatId, utils::command::BotCommands};

mod commands {
    // unreachable_code генерирует сам derive BotCommands, а не наш код.
    #![allow(unreachable_code)]

    use teloxide::utils::command::BotCommands;

    #[derive(BotCommands, Clone)]
    #[command(rename_rule = "lowercase", description = "Команды:")]
    pub enum Command {
        #[command(description = "список команд")]
        Help,
        #[command(description = "список пользователей")]
        Users,
        #[command(description = "удалить пользователя: /delete <id>")]
        Delete(String),
    }
}

use commands::Command;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let admin = admin_chat_id()?;
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;
    let bot = Bot::from_env();

    println!("bot started");

    let handler = Update::filter_message()
        // Чужие чаты молча игнорируем.
        .filter(move |msg: Message| msg.chat.id == admin)
        .filter_command::<Command>()
        .endpoint(answer);

    Dispatcher::builder(bot, handler)
        .dependencies(dptree::deps![db])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;
    Ok(())
}

async fn answer(
    bot: Bot,
    msg: Message,
    cmd: Command,
    db: DatabaseConnection,
) -> ResponseResult<()> {
    let text = match cmd {
        Command::Help => Command::descriptions().to_string(),
        Command::Users => list_users(&db).await,
        Command::Delete(arg) => match arg.trim().parse::<i32>() {
            Ok(id) => delete_user(&db, id).await,
            Err(_) => "Использование: /delete <id>".to_string(),
        },
    };
    reply(&bot, msg.chat.id, text).await
}

async fn reply(bot: &Bot, chat: ChatId, text: String) -> ResponseResult<()> {
    bot.send_message(chat, text).await?;
    Ok(())
}

async fn list_users(db: &DatabaseConnection) -> String {
    match user::Entity::find()
        .order_by_asc(user::Column::Id)
        .all(db)
        .await
    {
        Ok(users) if users.is_empty() => "Пользователей нет".to_string(),
        Ok(users) => users
            .iter()
            .map(|u| format!("{} — {}", u.id, u.name))
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => {
            eprintln!("database error: {e}");
            "Ошибка базы данных".to_string()
        }
    }
}

/// Удаляет пользователя вместе с его todo (иначе мешает внешний ключ).
async fn delete_user(db: &DatabaseConnection, id: i32) -> String {
    let result = db
        .transaction::<_, Option<(String, u64)>, sea_orm::DbErr>(|txn| {
            Box::pin(async move {
                let Some(found) = user::Entity::find_by_id(id).one(txn).await? else {
                    return Ok(None);
                };
                let todos = todo::Entity::delete_many()
                    .filter(todo::Column::UserId.eq(id))
                    .exec(txn)
                    .await?;
                user::Entity::delete_by_id(id).exec(txn).await?;
                Ok(Some((found.name, todos.rows_affected)))
            })
        })
        .await;

    match result {
        Ok(Some((name, todos))) => {
            format!("Пользователь {name} (id {id}) удалён, удалено todo: {todos}")
        }
        Ok(None) => format!("Пользователь с id {id} не найден"),
        Err(e) => {
            eprintln!("database error: {e}");
            "Ошибка базы данных".to_string()
        }
    }
}
