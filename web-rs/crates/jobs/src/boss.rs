//! A consumer of pg-boss's tables (12.x): take a job as its own `work()` does, and settle it.

use site_api::db::Db;
use site_api::fail::Fail;

pub struct Queue {
    fetch: String,
    complete: String,
    fail: String,
}

pub struct Taken {
    pub id: String,
    /// Which attempt this is. A job that expired and was taken again is not settled by the one that had it before.
    pub attempt: i32,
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
             returning j.id::text, j.retry_count"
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
        Ok(Queue { fetch, complete, fail })
    }

    pub async fn take(&self, db: &Db, name: &str) -> Result<Option<Taken>, Fail> {
        let name = name.to_owned();
        let row = db.one("jobs.fetch", &self.fetch, &[&name]).await?;
        row.map(|row| Ok(Taken { id: row.try_get(0)?, attempt: row.try_get(1)? })).transpose()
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
