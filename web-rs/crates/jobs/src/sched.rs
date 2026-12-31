//! The scheduler: what the `jobs` worker's pg-boss does besides handlers, when `JOBS_RUST` names `scheduler`
//! (docs/rust-jobs.md). It makes the queues and schedules (`plan`), fires the crons and supervises.
//!
//! The statements are the installed pg-boss's own (`sql.json`), so the claims and locks by which two Node instances
//! share the work hold between Node and Rust too: while containers are replaced and both run, a cron fires once and a
//! job expires once. The schema is installed and upgraded by Node, as before; on any other version than the one the
//! statements were written for, nothing is done.
//!
//! Not ported, because nothing here uses them: non-UTC, second and rrule schedules, `missed: once`, flows, queue
//! statistics history and the warnings pg-boss emits.

pub mod cron;
pub mod plan;

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use serde_json::{Map, Value, json};
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;
use tokio::sync::watch;
use tokio::task::JoinSet;

use plan::Call;

/// pg-boss's `cronMonitorIntervalSeconds` and `superviseIntervalSeconds`.
const CRON: Duration = Duration::from_secs(30);
const SUPERVISE: Duration = Duration::from_secs(60);
const SEND_IT: &str = "__pgboss__send-it";
const CHUNK: usize = 500;

type Row = HashMap<String, Option<String>>;

fn get<'a>(row: &'a Row, column: &str) -> Option<&'a str> {
    row.get(column)?.as_deref()
}

fn number(row: &Row, column: &str) -> f64 {
    get(row, column).and_then(|text| text.parse().ok()).unwrap_or(0.0)
}

/// A string as SQL, as pg-boss writes one.
fn lit(text: &str) -> String {
    format!("E'{}'", text.replace('\0', "").replace('\\', "\\\\").replace('\'', "''"))
}

/// `$1`, `$2`, ... replaced in one pass, so that what is put in is not read again.
fn bind(sql: &str, args: &[String]) -> String {
    let mut out = String::new();
    let mut rest = sql;
    while let Some(at) = rest.find('$') {
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        let after = after.get(1..).unwrap_or("");
        let digits = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        match after.get(..digits).and_then(|n| n.parse::<usize>().ok()).and_then(|n| args.get(n.checked_sub(1)?)) {
            Some(arg) => out.push_str(arg),
            None => {
                out.push('$');
                out.push_str(after.get(..digits).unwrap_or(""));
            }
        }
        rest = after.get(digits..).unwrap_or("");
    }
    out + rest
}

#[derive(Clone)]
pub struct Scheduler {
    db: Db,
    schema: String,
    sql: HashMap<String, Value>,
}

impl Scheduler {
    /// `schema` is checked by `Queue::new`.
    pub fn new(db: Db, schema: &str) -> Result<Scheduler, String> {
        let sql = serde_json::from_str(include_str!("sched/sql.json")).map_err(|why| format!("sql.json: {why}"))?;
        Ok(Scheduler { db, schema: schema.to_owned(), sql })
    }

    /// A statement of `sql.json` for this schema and job table.
    fn statement(&self, name: &str, table: &str) -> Result<String, Fail> {
        let text = self.sql.get(name).and_then(Value::as_str);
        let text = text.ok_or_else(|| Fail::broke(format_args!("sql.json has no {name}")))?;
        Ok(text.replace("pgb_s", &self.schema).replace("pgb_t", table))
    }

    async fn run(&self, sql: &str) -> Result<Vec<Row>, Fail> {
        let rows = self.db.batch("jobs.scheduler", sql).await?;
        Ok(rows.into_iter().map(|row| row.into_iter().collect()).collect())
    }

    async fn call_statement(&self, name: &str, args: &[String]) -> Result<Vec<Row>, Fail> {
        self.run(&bind(&self.statement(name, "job_common")?, args)).await
    }

    /// Whether the schema is the one the statements are for.
    pub async fn ready(&self) -> Result<(), Fail> {
        let wanted = self.sql.get("schema").and_then(Value::as_i64).unwrap_or(0).to_string();
        let rows = self.run(&format!("select version from {}.version", self.schema)).await?;
        match rows.first().and_then(|row| get(row, "version")) {
            Some(found) if found == wanted => Ok(()),
            found => Err(Fail::broke(format_args!("the pg-boss schema is version {found:?}, not {wanted}"))),
        }
    }

    async fn create(&self, queue: &str, options: &Value) -> Result<(), Fail> {
        let mut options = options.as_object().cloned().unwrap_or_default();
        options.entry("policy").or_insert_with(|| json!("standard"));
        let sql = self.statement("create_queue", "job_common")?;
        let sql = sql.replace("E'__name__'", &lit(queue));
        self.run(&sql.replace("E'\"__options__\"'", &lit(&Value::Object(options).to_string()))).await?;
        Ok(())
    }

    async fn call(&self, call: &Call) -> Result<(), Fail> {
        match call {
            Call::Create { queue, options } => self.create(queue, options).await,
            Call::Schedule { queue, cron, options } => {
                if cron::Cron::parse(cron).is_none() {
                    return Err(Fail::broke(format_args!("the cron {cron} cannot be read")));
                }
                let args = [queue, "", "cron", cron, "UTC", "{}", &options.to_string()].map(lit);
                self.call_statement("schedule", &args).await.map(|_| ())
            }
            Call::Unschedule(queue) => self.call_statement("unschedule", &[lit(queue), lit("")]).await.map(|_| ()),
            Call::Delete(queue) => {
                let found = format!("select name from {}.queue where name = {}", self.schema, lit(queue));
                if self.run(&found).await?.is_empty() {
                    return Ok(());
                }
                self.run(&format!("delete from {}.job where name = {}", self.schema, lit(queue))).await?;
                // The name goes into the text of this one as it is: only the retired names of the plan come here.
                let sql = self.statement("delete_queue", "job_common")?;
                self.run(&sql.replace("__name__", queue)).await.map(|_| ())
            }
        }
    }

    /// What the Node workers do as they start. One that fails does not stop the others.
    pub async fn apply(&self) -> Result<(), Fail> {
        let calls = plan::calls(&|name| std::env::var(name).ok()).map_err(Fail::broke)?;
        self.create(SEND_IT, &json!({})).await?;
        for call in &calls {
            if let Err(why) = self.call(call).await {
                eprintln!("[rmh-jobs] scheduler: {} failed: {why:?}", call.as_json());
            }
        }
        println!("[rmh-jobs] scheduler: queues and schedules written");
        Ok(())
    }

    /// One pass of pg-boss's timekeeper. How long to wait before the next.
    pub async fn tick(&self) -> Result<Duration, Fail> {
        let claim = self.run(&self.statement("cron_claim", "job_common")?).await?;
        let claim = claim.first().ok_or_else(|| Fail::broke("the version table is empty"))?;
        if get(claim, "claimed") != Some("t") {
            // Until the row that was lost to comes due, and a beat more.
            let age = get(claim, "elapsed").and_then(|text| text.parse::<f64>().ok()).unwrap_or(0.0);
            let age = Duration::try_from_secs_f64(age).unwrap_or_default();
            return Ok(CRON.saturating_sub(age) + Duration::from_secs(1));
        }
        let now = self.run(&self.statement("now", "job_common")?).await?;
        #[allow(clippy::cast_possible_truncation)]
        let now = now.first().map_or(0.0, |row| number(row, "time")) as i64;
        // With a cron of five fields, the one minute that can be due is the one now.
        let minute = At(now - now.rem_euclid(60_000));
        let schedules = self.run(&self.statement("schedules", "job_common")?).await?;
        let due: Vec<(Value, Vec<Value>)> = schedules.iter().filter_map(|row| occurrence(row, minute)).collect();
        for chunk in due.chunks(CHUNK) {
            if self.send(chunk).await.is_err() {
                // One bad row costs only its own jobs.
                for one in chunk {
                    if let Err(why) = self.send(std::slice::from_ref(one)).await {
                        eprintln!("[rmh-jobs] scheduler: {} could not be sent: {why:?}", one.0["name"]);
                    }
                }
            }
        }
        Ok(CRON)
    }

    /// Each schedule's cursor moves only if nobody has moved it, and the jobs go in with it.
    async fn send(&self, due: &[(Value, Vec<Value>)]) -> Result<(), Fail> {
        let payload: Vec<&Value> = due.iter().map(|(schedule, _)| schedule).collect();
        let jobs: Vec<&Value> = due.iter().flat_map(|(_, jobs)| jobs).collect();
        let args = [lit(&json!(payload).to_string()), lit(&json!(jobs).to_string())];
        let rows = self.call_statement("send_scheduled", &args).await?;
        let fired: Vec<Value> = rows
            .iter()
            .filter(|row| get(row, "inserted") == Some("t"))
            .filter_map(|row| {
                let id = get(row, "id")?;
                let job = jobs.iter().find(|job| job["id"].as_str() == Some(id) && job["slot"].is_string())?;
                Some(json!({ "name": job["name"], "key": job["scheduleKey"], "jobId": id }))
            })
            .collect();
        if !fired.is_empty() {
            self.call_statement("last_job_ids", &[lit(&json!(fired).to_string())]).await?;
        }
        Ok(())
    }

    /// One pass of pg-boss's supervisor: what is due of counting, expiry, deletion and index care.
    pub async fn supervise(&self, stopping: &watch::Receiver<bool>) -> Result<(), Fail> {
        let queues = self.run(&format!("select name, table_name from {}.queue order by name", self.schema)).await?;
        let mut tables: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for row in &queues {
            if let (Some(name), Some(table)) = (get(row, "name"), get(row, "table_name")) {
                tables.entry(table).or_default().push(name);
            }
        }
        let mut pinned = 0.0;
        for (table, names) in &tables {
            for chunk in names.chunks(100) {
                if *stopping.borrow() {
                    return Ok(());
                }
                pinned += self.monitor(table, chunk, stopping).await?;
                self.maintain(table, chunk, stopping).await?;
            }
        }
        if pinned > 0.0 {
            self.call_statement("backoff", &[pinned.to_string()]).await?;
        }
        self.run(&self.statement("instances_old", "job_common")?).await?;
        self.run(&self.statement("instances_dead", "job_common")?).await?;
        self.reindex(stopping).await
    }

    fn list(&self, statement: &str, table: &str, names: &[&str]) -> Result<String, Fail> {
        let list: Vec<String> = names.iter().map(|name| lit(name)).collect();
        Ok(self.statement(statement, table)?.replace("E'__queues__'", &list.join(",")))
    }

    fn array(names: &[&str]) -> String {
        let list: Vec<String> = names.iter().map(|name| lit(name)).collect();
        format!("ARRAY[{}]", list.join(","))
    }

    fn limit(&self, name: &str) -> f64 {
        self.sql.get(name).and_then(Value::as_str).and_then(|text| text.parse().ok()).unwrap_or(1.0)
    }

    /// Counts the queues whose turn it is and fails their jobs that ran too long or stopped beating.
    async fn monitor(&self, table: &str, names: &[&str], stopping: &watch::Receiver<bool>) -> Result<f64, Fail> {
        let claim = bind(&self.statement("monitor_claim", table)?, &[Self::array(names)]);
        let claimed = self.run(&claim).await?;
        let names: Vec<&str> = claimed.iter().filter_map(|row| get(row, "name")).collect();
        let Some(first) = claimed.first() else { return Ok(0.0) };
        let mut pinned = 0.0f64;
        if get(first, "refreshStats") != Some("f") {
            let counted = self.run(&self.list("cache_stats", table, &names)?).await?;
            pinned = counted.iter().map(|row| number(row, "pinSeconds")).fold(0.0, f64::max);
        }
        for statement in ["expire", "heartbeat"] {
            let sql = self.list(statement, table, &names)?;
            while !*stopping.borrow() {
                let rows = self.run(&sql).await?;
                let picked = rows.iter().find(|row| row.contains_key("expiryPicked"));
                if picked.map_or(0.0, |row| number(row, "expiryPicked")) < self.limit("expiry_batch") {
                    break;
                }
            }
        }
        Ok(pinned)
    }

    /// Deletes what is past keeping from the queues whose turn it is (once a day each).
    async fn maintain(&self, table: &str, names: &[&str], stopping: &watch::Receiver<bool>) -> Result<(), Fail> {
        let claim = bind(&self.statement("maintain_claim", table)?, &[Self::array(names)]);
        let claimed = self.run(&claim).await?;
        let names: Vec<&str> = claimed.iter().filter_map(|row| get(row, "name")).collect();
        let on = claimed.first().and_then(|row| get(row, "claimedOn").or_else(|| get(row, "claimed_on")));
        for (at, name) in names.iter().enumerate() {
            let done = self.clear(table, name, stopping).await;
            if !matches!(done, Ok(true)) {
                // The claim is given back on those not finished, so that the next pass takes them.
                if let Some(on) = on {
                    let left = Self::array(names.get(at..).unwrap_or_default());
                    let release = bind(&self.statement("maintain_release", table)?, &[left, lit(on)]);
                    self.run(&release).await?;
                }
                return done.map(|_| ());
            }
        }
        Ok(())
    }

    /// Runs a statement in batches until its cursor ends, adding up what it counts. False if stopped half way.
    async fn walk(
        &self,
        statements: [String; 2],
        stopping: &watch::Receiver<bool>,
        tally: &mut [f64; 3],
    ) -> Result<bool, Fail> {
        let [first, next] = statements;
        let mut sql = first;
        while !*stopping.borrow() {
            let rows = self.run(&sql).await?;
            let row = rows.iter().find(|row| row.contains_key("walkCursor"));
            let row = row.ok_or_else(|| Fail::broke("a maintenance batch gave no row"))?;
            for (sum, column) in tally.iter_mut().zip(["retained", "deleted", "deletedRetained"]) {
                *sum += number(row, column);
            }
            match get(row, "walkCursor") {
                Some(cursor) => sql = next.replace("E'__after__'", &lit(cursor)),
                None => return Ok(true),
            }
        }
        Ok(false)
    }

    async fn clear(&self, table: &str, name: &str, stopping: &watch::Receiver<bool>) -> Result<bool, Fail> {
        let time = self.run(&self.statement("now", table)?).await?;
        let before = time.first().map_or(0.0, |row| number(row, "time")) - self.limit("delta_lag_ms");
        let of = |statement: &str| -> Result<String, Fail> {
            let sql = self.statement(statement, table)?;
            Ok(sql.replace("E'__name__'", &lit(name)).replace("1234567::float8", &format!("{before}::float8")))
        };
        let mut tally = [0.0; 3];
        let done = self.walk([of("deletion")?, of("deletion_after")?], stopping, &mut tally).await;
        let [retained, deleted, deleted_retained] = tally;
        if matches!(done, Ok(true)) {
            let args = [lit(name), retained.to_string(), before.to_string()];
            self.run(&bind(&self.statement("retained_set", table)?, &args)).await?;
        } else if deleted > 0.0 {
            let args = [lit(name), deleted_retained.to_string(), deleted.to_string()];
            self.run(&bind(&self.statement("retained_reduce", table)?, &args)).await?;
        }
        let done = done?;
        let children = self.walk([of("children")?, of("children_after")?], stopping, &mut [0.0; 3]).await?;
        let parents = self.walk([of("parents")?, of("parents_after")?], stopping, &mut [0.0; 3]).await?;
        let edgeless = bind(&self.statement("edgeless", table)?, &[lit(name)]);
        while !*stopping.borrow() {
            let rows = self.run(&edgeless).await?;
            if rows.first().map_or(0.0, |row| number(row, "cleared")) < self.limit("edgeless_batch") {
                break;
            }
        }
        Ok(done && children && parents)
    }

    /// Rebuilds bloated indexes of the job table, once a day, those this role owns and that are not too large.
    async fn reindex(&self, stopping: &watch::Receiver<bool>) -> Result<(), Fail> {
        if self.run(&self.statement("reindex_claim", "job_common")?).await?.is_empty() {
            return Ok(());
        }
        let bloated = self.run(&self.statement("bloated", "job_common")?).await?;
        let targets: Vec<&str> = bloated
            .iter()
            .filter(|row| get(row, "owned") == Some("t") && number(row, "bytes") <= self.limit("reindex_max_bytes"))
            .filter_map(|row| get(row, "name"))
            .filter(|name| !name.contains('"'))
            .collect();
        if targets.is_empty() {
            return Ok(());
        }
        for row in self.run(&self.statement("reindex_leftovers", "job_common")?).await? {
            if let Some(name) = get(&row, "name").filter(|name| !name.contains('"')) {
                self.run(&self.statement("drop_index", "job_common")?.replace("__name__", name)).await?;
            }
        }
        for name in targets {
            if *stopping.borrow() {
                break;
            }
            if let Err(why) = self.run(&self.statement("reindex", "job_common")?.replace("__name__", name)).await {
                eprintln!("[rmh-jobs] scheduler: {name} was not rebuilt: {why:?}");
            }
        }
        Ok(())
    }
}

/// What a schedule sends for this minute: its part of the payload, and its job with the marker that stops a second.
fn occurrence(row: &Row, minute: At) -> Option<(Value, Vec<Value>)> {
    let (name, key, cron) = (get(row, "name")?, get(row, "key")?, get(row, "cron")?);
    let zone = get(row, "timezone").filter(|zone| !zone.is_empty()).unwrap_or("UTC");
    let json_of = |column: &str| get(row, column).map(|text| serde_json::from_str::<Value>(text).unwrap_or_default());
    let data = json_of("data").unwrap_or(Value::Null);
    let options = json_of("options").unwrap_or(Value::Null);
    let parsed = cron::Cron::parse(cron).filter(|_| {
        get(row, "kind").is_none_or(|kind| kind == "cron")
            && zone == "UTC"
            && ["precision", "missed", "singletonNextSlot"].iter().all(|option| options[option].is_null())
    });
    let Some(parsed) = parsed else {
        eprintln!("[rmh-jobs] scheduler: the schedule of {name} ({cron}, {zone}) needs what only Node does");
        return None;
    };
    if !parsed.matches(minute) {
        return None;
    }
    let at = iso(minute);
    let slot = at.get(..19)?.replace('T', " ");
    let bridge = format!("{}__{key}", name.replace('_', "\\_"));
    let mut job: Map<String, Value> = options.as_object().cloned().unwrap_or_default();
    job.remove("tz");
    job.remove("key");
    job.entry("priority").or_insert(json!(0));
    let fields = json!({
        "id": site_api::id::uuid_v4(), "name": name, "data": data, "singletonOffset": 0,
        "scheduleKey": key, "occurrence": at, "slot": slot, "bridgeKey": bridge, "nextSlot": false,
    });
    job.extend(fields.as_object().cloned().unwrap_or_default());
    let marker = json!({
        "id": site_api::id::uuid_v4(), "name": SEND_IT, "scheduleName": name, "scheduleKey": key, "occurrence": at,
        "singletonKey": bridge, "bridgeSlot": slot, "state": "completed",
        "data": { "name": name, "key": key, "slot": slot },
    });
    let schedule = json!({
        "name": name, "key": key, "cron": cron, "timezone": zone, "data": data, "options": options, "through": at,
    });
    Some((schedule, vec![Value::Object(job), marker]))
}

fn iso(at: At) -> String {
    let (year, month, day) = at.date();
    let of_day = at.0.rem_euclid(site_api::js::DAY) / 1000;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z", of_day / 3600, of_day / 60 % 60, of_day % 60)
}

/// Starts the timekeeper and the supervisor, each on a task of its own, so that neither waits for the other.
pub fn serve(scheduler: Scheduler, stopping: watch::Receiver<bool>, tasks: &mut JoinSet<()>) {
    tasks.spawn(async move {
        let mut stopping = stopping;
        let mut applied = false;
        // Until the queues are written, nothing is fired or supervised.
        while !applied && !*stopping.borrow() {
            match scheduler.ready().await {
                Ok(()) => match scheduler.apply().await {
                    Ok(()) => applied = true,
                    Err(why) => eprintln!("[rmh-jobs] scheduler: not started: {why:?}"),
                },
                Err(why) => eprintln!("[rmh-jobs] scheduler: not started: {why:?}"),
            }
            if !applied {
                pause(&mut stopping, CRON).await;
            }
        }
        let cron = keep_time(scheduler.clone(), stopping.clone());
        tokio::join!(cron, watch_over(scheduler, stopping));
    });
}

async fn pause(stopping: &mut watch::Receiver<bool>, wait: Duration) {
    if !*stopping.borrow() {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            _ = stopping.changed() => {}
        }
    }
}

async fn keep_time(scheduler: Scheduler, mut stopping: watch::Receiver<bool>) {
    while !*stopping.borrow() {
        let passed = match scheduler.ready().await {
            Ok(()) => scheduler.tick().await,
            Err(why) => Err(why),
        };
        let wait = passed.unwrap_or_else(|why| {
            eprintln!("[rmh-jobs] scheduler: the crons were not looked at: {why:?}");
            CRON
        });
        pause(&mut stopping, wait).await;
    }
}

async fn watch_over(scheduler: Scheduler, mut stopping: watch::Receiver<bool>) {
    while !*stopping.borrow() {
        let passed = match scheduler.ready().await {
            Ok(()) => scheduler.supervise(&stopping).await,
            Err(why) => Err(why),
        };
        if let Err(why) = passed {
            eprintln!("[rmh-jobs] scheduler: supervision failed: {why:?}");
        }
        pause(&mut stopping, SUPERVISE).await;
    }
}
