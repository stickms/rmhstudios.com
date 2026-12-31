//! `rmh-jobs`: takes the jobs that `JOBS_RUST` names from the queue (docs/rust-jobs.md).
//!
//! `rmh-jobs run <name> [<moment in ms> [<data>]]` does one job's work once, without the queue.
//! `rmh-jobs send <name> <data> [<singleton key>]` puts a job in the queue, as the jobs send their own.
//! `rmh-jobs schedule plan|apply|tick|supervise` does one step of the scheduler once; `due <cron> <ms>...` says which of
//! the minutes a cron has.

use std::process::ExitCode;
use std::time::Duration;

use serde_json::Value;
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;
use site_jobs::boss::{Queue, Send, Taken};
use site_jobs::sched::{self, Scheduler};
use site_jobs::{Ctx, Job, jobs, names_in};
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
    let (stop, stopping) = watch::channel(false);
    let queue = || Queue::new(&set("PGBOSS_SCHEMA").unwrap_or_else(|| "pgboss".to_owned()));
    let data = |text: Option<&String>| match text {
        Some(text) => serde_json::from_str::<Value>(text).map_err(|why| format!("the data is no JSON: {why}")),
        None => Ok(Value::Object(Default::default())),
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["run", name, ..] => {
            let mut ctx = Ctx::new(database()?, queue()?, stopping);
            if let Some(ms) = args.get(2) {
                ctx.now = At(ms.parse().map_err(|_| "the moment is no number")?);
            }
            let done = site_jobs::run(&ctx, name, &data(args.get(3))?).await;
            // What the job began beside itself: a push, a webhook.
            site_api::settled().await;
            return done.map_err(|why| format!("{name} failed: {why:?}"));
        }
        ["send", name, ..] => {
            let options = Send { singleton_key: args.get(3).map(String::as_str), ..Send::default() };
            let sent = queue()?.send(&database()?, name, &data(args.get(2))?, options).await;
            return sent.map(|_| ()).map_err(|why| format!("{name} was not sent: {why:?}"));
        }
        ["schedule", "plan"] => {
            let calls = sched::plan::calls(&|name| std::env::var(name).ok())?;
            println!("{}", Value::Array(calls.iter().map(sched::plan::Call::as_json).collect()));
            return Ok(());
        }
        ["schedule", "due", cron, moments @ ..] => {
            let cron = sched::cron::Cron::parse(cron).ok_or("the cron cannot be read")?;
            let due = |ms: &&str| ms.parse().map(|ms| cron.matches(At(ms))).unwrap_or(false);
            println!("{}", Value::from(moments.iter().map(due).collect::<Vec<_>>()));
            return Ok(());
        }
        ["schedule", step] => {
            let scheduler = scheduler(database()?)?;
            let done = match *step {
                "apply" => match scheduler.ready().await {
                    Ok(()) => scheduler.apply().await,
                    Err(why) => Err(why),
                },
                "tick" => scheduler.tick().await.map(|_| ()),
                "supervise" => scheduler.supervise(&stopping).await,
                _ => return Err(format!("no step is called {step}")),
            };
            return done.map_err(|why| format!("{step} failed: {why:?}"));
        }
        _ => {}
    }
    let asked = set("JOBS_RUST").unwrap_or_default();
    let mut taken: Vec<Job> = Vec::new();
    let schedules = names_in(&asked).contains(&site_jobs::SCHEDULER);
    for name in names_in(&asked).into_iter().filter(|name| *name != site_jobs::SCHEDULER) {
        match jobs().find(|job| job.name == name) {
            Some(job) if !taken.iter().any(|taken| taken.name == job.name) => taken.push(*job),
            Some(_) => {}
            None => eprintln!("[rmh-jobs] JOBS_RUST names {name}, which only Node can run"),
        }
    }
    let mut workers = JoinSet::new();
    // With nothing to do it asks nothing of the database and waits: a process that ends is started again, for ever.
    if schedules || !taken.is_empty() {
        let db = database()?;
        if schedules {
            println!("[rmh-jobs] started the scheduler");
            sched::serve(scheduler(db.clone())?, stopping.clone(), &mut workers);
        }
        let ctx = Ctx::new(db.clone(), queue()?, stopping.clone());
        for job in &taken {
            println!("[rmh-jobs] started {}", job.name);
            for _ in 0..job.workers {
                workers.spawn(work(ctx.clone(), *job, stopping.clone()));
            }
        }
        let names: Vec<&str> = taken.iter().map(|job| job.name).collect();
        site_jobs::serve(&ctx, &names, &mut workers);
        tokio::spawn(db.tidy());
    }
    signal().await?;
    println!("[rmh-jobs] stopping");
    let _ = stop.send(true);
    while workers.join_next().await.is_some() {}
    // A push or a webhook that a job began. Docker's own grace is the limit on it.
    let _ = tokio::time::timeout(DRAIN / 3, site_api::settled()).await;
    Ok(())
}

fn scheduler(db: Db) -> Result<Scheduler, String> {
    let schema = set("PGBOSS_SCHEMA").unwrap_or_else(|| "pgboss".to_owned());
    // The name goes into the text of the statements: this is where it is checked.
    Queue::new(&schema)?;
    Scheduler::new(db, &schema)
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
async fn work(ctx: Ctx, job: Job, mut stopping: watch::Receiver<bool>) {
    while !*stopping.borrow() {
        match ctx.queue.take(&ctx.db, job.name).await {
            Ok(Some(taken)) => perform(&ctx, job.name, &taken, &mut stopping).await,
            Ok(None) => {}
            Err(why) => eprintln!("[rmh-jobs] {}: no job could be taken: {why:?}", job.name),
        }
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(job.poll_seconds)) => {}
            _ = stopping.changed() => {}
        }
    }
}

async fn perform(ctx: &Ctx, name: &'static str, taken: &Taken, stopping: &mut watch::Receiver<bool>) {
    let (db, queue) = (&ctx.db, &ctx.queue);
    // A task of its own, so that no time limit is ever on a query: a panic is caught, and giving up leaves it running.
    let mut task = tokio::spawn({
        let mut ctx = ctx.clone();
        ctx.now = At::now();
        let data = taken.data.clone();
        async move { site_jobs::run(&ctx, name, &data).await }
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
