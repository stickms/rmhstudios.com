//! `rmh-jobs`: takes the jobs that `JOBS_RUST` names from the queue (docs/rust-jobs.md).
//!
//! `rmh-jobs run <name> [<moment in ms>]` does one job's work once, without the queue.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;
use site_jobs::boss::{Queue, Taken};
use site_jobs::{JOBS, Job, names_in};
use tokio::sync::watch;
use tokio::task::JoinSet;

/// How long a stopping process waits for the jobs it is running, as the `jobs` worker does.
const DRAIN: Duration = Duration::from_secs(30);

#[tokio::main]
async fn main() -> ExitCode {
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("[rmh-jobs] {why}");
            ExitCode::FAILURE
        }
    }
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

async fn start() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, name, rest @ ..] = args.as_slice()
        && command == "run"
    {
        let now = match rest.first() {
            Some(ms) => At(ms.parse().map_err(|_| "the moment is no number")?),
            None => At::now(),
        };
        return site_jobs::run(&database()?, name, now).await.map_err(|why| format!("{name} failed: {why:?}"));
    }
    let asked = set("JOBS_RUST").unwrap_or_default();
    let mut jobs: Vec<Job> = Vec::new();
    for name in names_in(&asked) {
        match JOBS.iter().find(|job| job.name == name) {
            Some(job) if !jobs.iter().any(|taken| taken.name == job.name) => jobs.push(*job),
            Some(_) => {}
            None => eprintln!("[rmh-jobs] JOBS_RUST names {name}, which only Node can run"),
        }
    }
    let (stop, stopping) = watch::channel(false);
    let mut workers = JoinSet::new();
    // With nothing to do it asks nothing of the database and waits: a process that ends is started again, for ever.
    if !jobs.is_empty() {
        let db = database()?;
        let queue = Arc::new(Queue::new(&set("PGBOSS_SCHEMA").unwrap_or_else(|| "pgboss".to_owned()))?);
        for job in jobs {
            println!("[rmh-jobs] started {}", job.name);
            workers.spawn(work(db.clone(), queue.clone(), job, stopping.clone()));
        }
        tokio::spawn(db.tidy());
    }
    signal().await?;
    println!("[rmh-jobs] stopping");
    let _ = stop.send(true);
    while workers.join_next().await.is_some() {}
    Ok(())
}

fn database() -> Result<Db, String> {
    let url = set("DATABASE_URL").ok_or("DATABASE_URL is not set")?;
    Db::open(&url, "2").map_err(|why| format!("DATABASE_URL {why}"))
}

async fn signal() -> Result<(), String> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
    let mut int = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
    Ok(())
}

/// One queue, one job at a time.
async fn work(db: Db, queue: Arc<Queue>, job: Job, mut stopping: watch::Receiver<bool>) {
    while !*stopping.borrow() {
        match queue.take(&db, job.name).await {
            Ok(Some(taken)) => perform(&db, &queue, job.name, &taken, &mut stopping).await,
            Ok(None) => {}
            Err(why) => eprintln!("[rmh-jobs] {}: no job could be taken: {why:?}", job.name),
        }
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(job.poll_seconds)) => {}
            _ = stopping.changed() => {}
        }
    }
}

async fn perform(db: &Db, queue: &Queue, name: &'static str, taken: &Taken, stopping: &mut watch::Receiver<bool>) {
    // A task of its own, so that no time limit is ever on a query: a panic is caught, and giving up leaves it running.
    let mut task = tokio::spawn({
        let db = db.clone();
        async move { site_jobs::run(&db, name, At::now()).await }
    });
    let done = tokio::select! {
        done = &mut task => Some(done),
        _ = stopping.changed() => tokio::time::timeout(DRAIN, &mut task).await.ok(),
    };
    let failed = match done {
        Some(Ok(Ok(()))) => None,
        Some(Ok(Err(why))) => Some(match why {
            Fail::Broke(broke) => broke.why.clone(),
            other => format!("{other:?}"),
        }),
        Some(Err(panic)) => Some(panic.to_string()),
        None => Some("shut down while active".to_owned()),
    };
    if let Some(why) = &failed {
        eprintln!("[rmh-jobs] {name} failed: {why}");
    }
    // A connection lost just now is often there again. If it is not, the job expires and Node's supervisor takes it up.
    for wait in [1, 5, 0] {
        let settled = match &failed {
            None => queue.complete(db, name, taken).await,
            Some(why) => queue.fail(db, name, taken, why).await,
        };
        match settled {
            Ok(()) => return,
            Err(why) => eprintln!("[rmh-jobs] {name}: could not be settled: {why:?}"),
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}
