//! A consumer of pg-boss's tables (12.x): take a job as its own `work()` does, and settle it.

use serde_json::Value;
use site_api::db::{Args, Db};
use site_api::fail::Fail;

pub struct Queue {
    send: String,
    fetch: String,
    complete: String,
    fail: String,
}

pub struct Taken {
    pub id: String,
    /// Which attempt this is. A job that expired and was taken again is not settled by the one that had it before.
    pub attempt: i32,
    /// How often it may be tried again.
    pub retry_limit: i32,
    /// What it was sent with; `{}` for a cron's.
    pub data: Value,
}

/// What `send` may say of a job, as the options of pg-boss's `send`. The rest is the queue's own.
#[derive(Default)]
pub struct Send<'a> {
    pub singleton_key: Option<&'a str>,
    pub singleton_seconds: Option<i64>,
    pub start_after_seconds: i64,
    pub retry_limit: Option<i32>,
    pub retry_delay: Option<i32>,
    pub expire_seconds: Option<i32>,
}

impl Queue {
    /// `schema` goes into the text of the statements, so it is letters, digits and `_` alone.
    pub fn new(schema: &str) -> Result<Queue, String> {
        if schema.is_empty() || !schema.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(format!("PGBOSS_SCHEMA is no name: {schema}"));
        }
        // `fetchNextJob` in pg-boss's plans.js, for one job of a queue with no groups, priorities or singleton policy.
        let fetch = format!(
            "with next as (
               select j.id from {schema}.job j
                where j.name = $1 and j.state < 'active' and not j.blocked
                  and not exists (select 1 from {schema}.queue q where q.name = $1 and q.paused_on is not null)
                  and j.start_after <= {schema}.job_now()
                order by j.priority desc, j.created_on limit 1
                for update of j skip locked)
             update {schema}.job j set state = 'active', started_on = {schema}.job_now(),
                    heartbeat_on = {schema}.job_now(),
                    retry_count = case when started_on is not null then retry_count + 1 else retry_count end
               from next where j.name = $1 and j.id = next.id
             returning j.id::text, j.retry_count, j.retry_limit, j.data::text"
        );
        let complete = format!(
            "update {schema}.job set completed_on = {schema}.job_now(), state = 'completed', output = null
              where name = $1 and id = $2::text::uuid and state = 'active' and retry_count = $3"
        );
        // As `failJobs`, without the dead letter queues, which no queue here has.
        let fail = format!(
            "update {schema}.job set
                    state = case when retry_count < retry_limit then 'retry' else 'failed' end::{schema}.job_state,
                    completed_on = case when retry_count < retry_limit then null else {schema}.job_now() end,
                    start_after = case when retry_count >= retry_limit then start_after
                      when not retry_backoff then {schema}.job_now() + retry_delay * interval '1s'
                      else {schema}.job_now() + least(retry_delay_max,
                             greatest(retry_delay, 1) * (2 ^ least(16, retry_count + 1) / 2) * (1 + random()))
                             * interval '1s' end,
                    keep_until = case when retry_count >= retry_limit then keep_until
                      else keep_until + retry_delay * interval '1s' end,
                    output = $4::text::jsonb
              where name = $1 and id = $2::text::uuid and state = 'active' and retry_count = $3"
        );
        // `insertJobs` in pg-boss's plans.js, for one job with no group, priority or dependency.
        let send = format!(
            "insert into {schema}.job (id, name, data, priority, start_after, created_on, singleton_key, singleton_on,
                    expire_seconds, deletion_seconds, keep_until, retry_limit, retry_delay, retry_backoff,
                    retry_delay_max, policy, dead_letter, heartbeat_seconds)
             select gen_random_uuid(), q.name, $2::text::jsonb, 0, t.at, {schema}.job_now(), $3::text,
                    case when $4::int8 is not null then 'epoch'::timestamp + interval '1s'
                      * ($4::int8 * floor(date_part('epoch', {schema}.job_now()) / $4::int8)) end,
                    coalesce($8::int4, q.expire_seconds), q.deletion_seconds, t.at + q.retention_seconds * interval '1s',
                    coalesce($6::int4, q.retry_limit), coalesce($7::int4, q.retry_delay), q.retry_backoff,
                    q.retry_delay_max, q.policy, q.dead_letter, q.heartbeat_seconds
               from {schema}.queue q, (select {schema}.job_now() + $5::int8 * interval '1s' as at) t
              where q.name = $1
             on conflict do nothing returning id::text"
        );
        Ok(Queue { send, fetch, complete, fail })
    }

    /// Puts a job in a queue that the Node worker made. None where the queue's policy or a singleton refuses it (or
    /// there is no such queue), as pg-boss's `send`.
    pub async fn send(&self, db: &Db, name: &str, data: &Value, options: Send<'_>) -> Result<Option<String>, Fail> {
        let (name, data) = (name.to_owned(), data.to_string());
        let key = options.singleton_key.map(str::to_owned);
        let args: Args<'_> = &[
            &name,
            &data,
            &key,
            &options.singleton_seconds,
            &options.start_after_seconds,
            &options.retry_limit,
            &options.retry_delay,
            &options.expire_seconds,
        ];
        let row = db.one("jobs.send", &self.send, args).await?;
        row.map(|row| Ok(row.try_get(0)?)).transpose()
    }

    pub async fn take(&self, db: &Db, name: &str) -> Result<Option<Taken>, Fail> {
        let name = name.to_owned();
        let row = db.one("jobs.fetch", &self.fetch, &[&name]).await?;
        row.map(|row| {
            let data: Option<String> = row.try_get(3)?;
            let data = data.and_then(|text| serde_json::from_str(&text).ok()).filter(|data: &Value| !data.is_null());
            let data = data.unwrap_or_else(|| Value::Object(Default::default()));
            Ok(Taken { id: row.try_get(0)?, attempt: row.try_get(1)?, retry_limit: row.try_get(2)?, data })
        })
        .transpose()
    }

    pub async fn complete(&self, db: &Db, name: &str, job: &Taken) -> Result<(), Fail> {
        let name = name.to_owned();
        db.all("jobs.complete", &self.complete, &[&name, &job.id, &job.attempt]).await?;
        Ok(())
    }

    pub async fn fail(&self, db: &Db, name: &str, job: &Taken, why: &str) -> Result<(), Fail> {
        let name = name.to_owned();
        let output = serde_json::json!({ "message": why }).to_string();
        db.all("jobs.fail", &self.fail, &[&name, &job.id, &job.attempt, &output]).await?;
        Ok(())
    }
}
