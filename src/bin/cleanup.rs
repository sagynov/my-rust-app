use apalis::prelude::*;
use apalis_cron::{CronScheduler, Tick};
use cron::Schedule;
use myapp::entity::todo;
use sea_orm::{ColumnTrait, Database, DatabaseConnection, EntityTrait, QueryFilter};
use std::str::FromStr;

async fn cleanup(_tick: Tick, db: Data<DatabaseConnection>) -> Result<(), BoxDynError> {
    let res = todo::Entity::delete_many()
        .filter(todo::Column::Done.eq(true))
        .exec(&*db)
        .await?;
    println!("cleanup: deleted {} done todos", res.rows_affected);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let db = Database::connect(std::env::var("DATABASE_URL")?).await?;

    // сек мин час день месяц день_недели: раз в час, в начале часа
    let schedule = Schedule::from_str("0 0 * * * *")?;

    let worker = WorkerBuilder::new("cleanup-worker")
        .backend(CronScheduler::new(schedule))
        .data(db)
        .build(cleanup);

    if let Err(e) = worker.run().await {
        eprintln!("worker error: {e:?}");
    }
    Ok(())
}
