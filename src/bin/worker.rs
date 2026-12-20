use apalis::prelude::*;
use apalis_redis::RedisStorage;
use myapp::WelcomeJob;

async fn send_welcome(job: WelcomeJob) -> Result<(), BoxDynError> {
    println!("welcome job: user {}", job.user_id);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let conn = apalis_redis::connect(std::env::var("REDIS_URL")?).await?;
    let storage: RedisStorage<WelcomeJob> = RedisStorage::new(conn);

    let worker = WorkerBuilder::new("welcome-worker")
        .backend(storage)
        .build(send_welcome);

    if let Err(e) = worker.run().await {
        eprintln!("worker error: {e:?}");
    }
    Ok(())
}
