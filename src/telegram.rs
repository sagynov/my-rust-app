//! Общие настройки Telegram для бинарей `worker` и `bot`.
//! Токен бота берётся из `TELOXIDE_TOKEN` (`Bot::from_env()`).

use teloxide::types::ChatId;

/// Чат администратора из `ADMIN_CHAT_ID`: сюда идут уведомления,
/// и только отсюда бот принимает команды.
pub fn admin_chat_id() -> Result<ChatId, Box<dyn std::error::Error>> {
    let raw = std::env::var("ADMIN_CHAT_ID").map_err(|_| "ADMIN_CHAT_ID is not set")?;
    let id: i64 = raw
        .trim()
        .parse()
        .map_err(|_| "ADMIN_CHAT_ID must be an integer")?;
    Ok(ChatId(id))
}
