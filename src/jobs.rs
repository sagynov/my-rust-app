//! Типы задач для фоновой очереди (Redis через apalis).
//! Используются и API (кладёт задачу), и `bin/worker` (обрабатывает).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WelcomeJob {
    pub user_id: i32,
    /// `default` — чтобы задачи, поставленные до появления поля, всё ещё читались.
    #[serde(default)]
    pub name: String,
}
