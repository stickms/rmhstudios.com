//! What a job works with.

use std::sync::Arc;

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;
use site_api::{App, Build};
use tokio::sync::{OnceCell, watch};

use crate::boss::Queue;

#[derive(Clone)]
pub struct Ctx {
    pub db: Db,
    pub queue: Arc<Queue>,
    /// The moment the job runs as of. A test gives it.
    pub now: At,
    /// True from the moment the process is told to stop. A long job looks here between its steps.
    pub stopping: watch::Receiver<bool>,
    app: Arc<OnceCell<Arc<App>>>,
}

impl Ctx {
    pub fn new(db: Db, queue: Queue, stopping: watch::Receiver<bool>) -> Ctx {
        Ctx { db, queue: Arc::new(queue), now: At::now(), stopping, app: Arc::default() }
    }

    /// What `site-api`'s functions work with (Redis, the files, the cache, what the Vite build says), made when a job
    /// first asks: a process that only sweeps tables needs none of it.
    pub async fn app(&self) -> Result<&Arc<App>, Fail> {
        self.app
            .get_or_try_init(|| async {
                let app = App::for_worker(self.db.clone(), build()?).map_err(Fail::broke)?;
                // Not connected the moment it is made, and a command sent then is dropped without a word. With Redis
                // down, jobs go on as the site does without it.
                if let Some(redis) = &app.redis {
                    for _ in 0..100 {
                        if redis.sent("jobs:ping", b"").await {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                }
                Ok(app)
            })
            .await
    }
}

/// The `api` part of the file the web server reads (`WEB_RS_BUILD`). Without it, as on a machine that built nothing,
/// a notice has no English and a file no public address, so it is an error and not an empty answer.
fn build() -> Result<Build, Fail> {
    let path = std::env::var("WEB_RS_BUILD").unwrap_or_else(|_| ".output/server/web-rs.json".to_owned());
    let broke = |why: String| Fail::broke(format_args!("{path}: {why}"));
    let text = std::fs::read(&path).map_err(|e| broke(e.to_string()))?;
    let mut file: serde_json::Value = serde_json::from_slice(&text).map_err(|e| broke(e.to_string()))?;
    serde_json::from_value(file["api"].take()).map_err(|e| broke(e.to_string()))
}
