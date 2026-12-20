//! Обработчик очереди: на каждую регистрацию шлёт уведомление админу в Telegram.

use apalis::prelude::*;
use apalis_redis::RedisStorage;
use myapp::{WelcomeJob, telegram::admin_chat_id};
use teloxide::{prelude::*, types::ChatId};

#[derive(Clone)]
struct Notifier {
    bot: Bot,
    chat: ChatId,
}

async fn send_welcome(job: WelcomeJob, notifier: Data<Notifier>) -> Result<(), BoxDynError> {
    println!("welcome job: user {}", job.user_id);
    let text = format!(
        "Новый пользователь: {} (id {})",
        if job.name.is_empty() {
            "—"
        } else {
            &job.name
        },
        job.user_id
    );
    notifier.bot.send_message(notifier.chat, text).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let notifier = Notifier {
        bot: Bot::from_env(),
        chat: admin_chat_id()?,
    };

    let conn = apalis_redis::connect(std::env::var("REDIS_URL")?).await?;
    let storage: RedisStorage<WelcomeJob> = RedisStorage::new(conn);

    let worker = WorkerBuilder::new("welcome-worker")
        .backend(storage)
        .data(notifier)
        .build(send_welcome);

    if let Err(e) = worker.run().await {
        eprintln!("worker error: {e:?}");
    }
    Ok(())
}
