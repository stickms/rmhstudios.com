//! The offers a member records on their applications, and the jobs they found elsewhere (`lib/rmhladder/offers.server.ts`,
//! `own-jobs.server.ts`). Every read and write is scoped to the caller: what is another's is a 404, the same answer as
//! what does not exist.

use http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::reply::{self, Reply};
use crate::valid::{Fields, No, array, integer, object, one_of, text};

use super::rmhladder::company_name;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmhladder/offers", list).limit(READ),
        endpoint(Method::POST, "/api/rmhladder/offers", record).limit(WRITE),
        endpoint(Method::PATCH, "/api/rmhladder/offers/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhladder/offers/$id", delete).limit(WRITE),
        endpoint(Method::POST, "/api/rmhladder/offers/$id/decide", decide).limit(WRITE),
        endpoint(Method::POST, "/api/rmhladder/own-jobs", create_job).limit(WRITE),
        endpoint(Method::PATCH, "/api/rmhladder/own-jobs/$id", update_job).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhladder/own-jobs/$id", delete_job).limit(WRITE),
    ]
}

fn refused(status: u16, text: &str) -> Fail {
    Reply::error(status, text).into()
}

/// `YYYY-MM-DD` of a moment, in UTC.
pub fn day_key(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// `parseDay`, and midnight of that day in UTC: a day that the calendar has, from the year 100 on.
fn parse_day(day: &str) -> Option<At> {
    let shaped = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let at = At::parse(day).filter(|_| shaped)?;
    (at.date().0 >= 100 && day_key(at) == day).then_some(at)
}

/* ------------------------------------------------------------------ offers */

/// `CURRENCY_CODES`.
const CURRENCIES: [&str; 155] = [
    "AED", "AFN", "ALL", "AMD", "ANG", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT", "BGN", "BHD", "BIF",
    "BMD", "BND", "BOB", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD", "CDF", "CHF", "CLP", "CNY", "COP", "CRC",
    "CUP", "CVE", "CZK", "DJF", "DKK", "DOP", "DZD", "EGP", "ERN", "ETB", "EUR", "FJD", "FKP", "GBP", "GEL", "GHS",
    "GIP", "GMD", "GNF", "GTQ", "GYD", "HKD", "HNL", "HTG", "HUF", "IDR", "ILS", "INR", "IQD", "IRR", "ISK", "JMD",
    "JOD", "JPY", "KES", "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD", "KZT", "LAK", "LBP", "LKR", "LRD", "LSL",
    "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU", "MUR", "MVR", "MWK", "MXN", "MYR", "MZN", "NAD",
    "NGN", "NIO", "NOK", "NPR", "NZD", "OMR", "PAB", "PEN", "PGK", "PHP", "PKR", "PLN", "PYG", "QAR", "RON", "RSD",
    "RUB", "RWF", "SAR", "SBD", "SCR", "SDG", "SEK", "SGD", "SHP", "SLE", "SOS", "SRD", "SSP", "STN", "SVC", "SYP",
    "SZL", "THB", "TJS", "TMT", "TND", "TOP", "TRY", "TTD", "TWD", "TZS", "UAH", "UGX", "USD", "UYU", "UZS", "VES",
    "VND", "VUV", "WST", "XAF", "XCD", "XOF", "XPF", "YER", "ZAR", "ZMW", "ZWL",
];
const PERIODS: &[&str] = &["year", "month", "hour"];
const PLACES: &[&str] = &["onsite", "hybrid", "remote"];
const MOST_OFFERS: i64 = 50;

/// The amounts of an offer, as they travel: minor units as digit strings. A change of one is a revision.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Amounts {
    currency: String,
    base_pay: String,
    pay_period: String,
    hours_per_week: Option<i64>,
    bonus_amount: Option<String>,
    bonus_percent: Option<i64>,
    sign_on: Option<String>,
    equity_grant: Option<String>,
    equity_years: Option<i64>,
}

impl Amounts {
    /// The first of `offerProblems`, in words.
    fn problem(&self) -> Option<&'static str> {
        if self.pay_period == "hour" && self.hours_per_week.unwrap_or(0) == 0 {
            Some("Hourly pay needs hours per week")
        } else if self.bonus_amount.is_some() && self.bonus_percent.is_some() {
            Some("Give the bonus as an amount or a percent, not both")
        } else if self.equity_grant.is_none() != self.equity_years.is_none() {
            Some("Equity needs both a grant value and a vesting length")
        } else {
            None
        }
    }
}

/// What a body says of an offer. None for what it leaves out; the inner None for `null`.
#[derive(Default)]
struct Said {
    currency: Option<&'static str>,
    base_pay: Option<String>,
    pay_period: Option<&'static str>,
    hours_per_week: Option<Option<i64>>,
    bonus_amount: Option<Option<String>>,
    bonus_percent: Option<Option<i64>>,
    sign_on: Option<Option<String>>,
    equity_grant: Option<Option<String>>,
    equity_years: Option<Option<i64>>,
    equity_note: Option<Option<String>>,
    location: Option<Option<String>>,
    remote: Option<Option<&'static str>>,
    pto_days: Option<Option<i64>>,
    start_date: Option<Option<At>>,
    deadline: Option<Option<At>>,
    notes: Option<Option<String>>,
}

/// Digits, at most 10^12.
fn minor_units(value: &Json) -> Result<String, No> {
    let text = value.as_str().ok_or(No)?;
    let digits = (1..=13).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let small = digits && text.parse::<i64>().is_ok_and(|amount| amount <= 1_000_000_000_000);
    if small { Ok(text.to_owned()) } else { Err(No) }
}

fn day(value: &Json) -> Result<At, No> {
    value.as_str().and_then(parse_day).ok_or(No)
}

fn words(most: usize) -> impl Fn(&Json) -> Result<String, No> {
    move |value| value.as_str().filter(|text| js::len(text) <= most).map(str::to_owned).ok_or(No)
}

impl Said {
    fn read(fields: Fields<'_>) -> Result<Said, No> {
        Ok(Said {
            currency: fields.maybe("currency", one_of(&CURRENCIES))?,
            base_pay: fields.maybe("basePay", minor_units)?,
            pay_period: fields.maybe("payPeriod", one_of(PERIODS))?,
            hours_per_week: fields.nullable("hoursPerWeek", integer(1..=168))?,
            bonus_amount: fields.nullable("bonusAmount", minor_units)?,
            bonus_percent: fields.nullable("bonusPercent", integer(0..=1000))?,
            sign_on: fields.nullable("signOn", minor_units)?,
            equity_grant: fields.nullable("equityGrant", minor_units)?,
            equity_years: fields.nullable("equityYears", integer(1..=20))?,
            equity_note: fields.nullable("equityNote", words(300))?,
            location: fields.nullable("location", words(120))?,
            remote: fields.nullable("remote", one_of(PLACES))?,
            pto_days: fields.nullable("ptoDays", integer(0..=365))?,
            start_date: fields.nullable("startDate", day)?,
            deadline: fields.nullable("deadline", day)?,
            notes: fields.nullable("notes", words(2000))?,
        })
    }

    /// Whether every field is there, as a new offer needs.
    fn whole(&self) -> bool {
        self.currency.is_some()
            && self.base_pay.is_some()
            && self.pay_period.is_some()
            && self.hours_per_week.is_some()
            && self.bonus_amount.is_some()
            && self.bonus_percent.is_some()
            && self.sign_on.is_some()
            && self.equity_grant.is_some()
            && self.equity_years.is_some()
            && self.equity_note.is_some()
            && self.location.is_some()
            && self.remote.is_some()
            && self.pto_days.is_some()
            && self.start_date.is_some()
            && self.deadline.is_some()
            && self.notes.is_some()
    }

    /// `before` with what was said in its place.
    fn over(&self, before: &Amounts) -> Amounts {
        let or =
            |said: &Option<Option<String>>, before: &Option<String>| said.clone().unwrap_or_else(|| before.clone());
        Amounts {
            currency: self.currency.map_or_else(|| before.currency.clone(), str::to_owned),
            base_pay: self.base_pay.clone().unwrap_or_else(|| before.base_pay.clone()),
            pay_period: self.pay_period.map_or_else(|| before.pay_period.clone(), str::to_owned),
            hours_per_week: self.hours_per_week.unwrap_or(before.hours_per_week),
            bonus_amount: or(&self.bonus_amount, &before.bonus_amount),
            bonus_percent: self.bonus_percent.unwrap_or(before.bonus_percent),
            sign_on: or(&self.sign_on, &before.sign_on),
            equity_grant: or(&self.equity_grant, &before.equity_grant),
            equity_years: self.equity_years.unwrap_or(before.equity_years),
        }
    }

    /// The columns to write, in the order Node writes them.
    fn set(&self, sql: &mut Sql) -> Result<Vec<(&'static str, String)>, Fail> {
        let mut set = Vec::new();
        let number = |text: &str| text.parse::<i64>().map_err(Fail::broke);
        let amount = |text: &Option<String>| text.as_deref().map(number).transpose();
        let whole = |value: Option<i64>| value.map(|value| value as i32);
        if let Some(value) = self.currency {
            set.push(("currency", sql.arg(value.to_owned())));
        }
        if let Some(value) = &self.base_pay {
            set.push((r#""basePay""#, sql.arg(number(value)?)));
        }
        if let Some(value) = self.pay_period {
            set.push((r#""payPeriod""#, sql.arg(value.to_owned())));
        }
        if let Some(value) = self.hours_per_week {
            set.push((r#""hoursPerWeek""#, sql.arg(whole(value))));
        }
        if let Some(value) = &self.bonus_amount {
            set.push((r#""bonusAmount""#, sql.arg(amount(value)?)));
        }
        if let Some(value) = self.bonus_percent {
            set.push((r#""bonusPercent""#, sql.arg(whole(value))));
        }
        if let Some(value) = &self.sign_on {
            set.push((r#""signOn""#, sql.arg(amount(value)?)));
        }
        if let Some(value) = &self.equity_grant {
            set.push((r#""equityGrant""#, sql.arg(amount(value)?)));
        }
        if let Some(value) = self.equity_years {
            set.push((r#""equityYears""#, sql.arg(whole(value))));
        }
        if let Some(value) = &self.equity_note {
            set.push((r#""equityNote""#, sql.arg(value.clone())));
        }
        if let Some(value) = &self.location {
            set.push(("location", sql.arg(value.clone())));
        }
        if let Some(value) = self.remote {
            set.push(("remote", sql.arg(value.map(str::to_owned))));
        }
        if let Some(value) = self.pto_days {
            set.push((r#""ptoDays""#, sql.arg(whole(value))));
        }
        if let Some(value) = self.start_date {
            set.push((r#""startDate""#, sql.arg(value)));
        }
        if let Some(value) = self.deadline {
            set.push(("deadline", sql.arg(value)));
        }
        if let Some(value) = &self.notes {
            set.push(("notes", sql.arg(value.clone())));
        }
        Ok(set)
    }
}

#[derive(Serialize)]
struct Pay {
    min: i32,
    max: i32,
    currency: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    id: String,
    application_id: String,
    currency: String,
    base_pay: String,
    pay_period: String,
    hours_per_week: Option<i32>,
    bonus_amount: Option<String>,
    bonus_percent: Option<i32>,
    sign_on: Option<String>,
    equity_grant: Option<String>,
    equity_years: Option<i32>,
    equity_note: Option<String>,
    location: Option<String>,
    remote: Option<String>,
    pto_days: Option<i32>,
    start_date: Option<String>,
    deadline: Option<String>,
    notes: Option<String>,
    state: String,
    revisions: Json,
    created_at: At,
    updated_at: At,
    company: String,
    title: String,
    posting_pay: Option<Pay>,
}

/// The offers of `o`, each with its application's job. The last column is the application's follow-up date.
pub const OFFERS: &str = r#"select o.id, o."applicationId", o.currency, o."basePay", o."payPeriod", o."hoursPerWeek",
    o."bonusAmount", o."bonusPercent", o."signOn", o."equityGrant", o."equityYears", o."equityNote", o.location, o.remote,
    o."ptoDays", o."startDate", o.deadline, o.notes, o.state, o.revisions, o."createdAt", o."updatedAt", c.name, j.title,
    j."payMinAnnual", j."payMaxAnnual", j."payCurrency", a."followUpDate"
    from ladder_offer o join ladder_application a on a.id = o."applicationId" join ladder_job j on j.id = a."jobId"
    join ladder_company c on c.id = j."companyId""#;

pub fn offer(row: &Row) -> Result<Offer, Fail> {
    let digits = |at: usize| Ok::<_, Fail>(row.try_get::<_, Option<i64>>(at)?.map(|amount| amount.to_string()));
    let (low, high): (Option<i32>, Option<i32>) = (row.try_get(24)?, row.try_get(25)?);
    let revisions: Json = row.try_get(19)?;
    let pay = match (low.filter(|pay| *pay != 0), high.filter(|pay| *pay != 0)) {
        (Some(min), Some(max)) => {
            let currency: Option<String> = row.try_get(26)?;
            Some(Pay { min, max, currency: currency.unwrap_or_else(|| "USD".to_owned()) })
        }
        _ => None,
    };
    Ok(Offer {
        id: row.try_get(0)?,
        application_id: row.try_get(1)?,
        currency: row.try_get(2)?,
        base_pay: row.try_get::<_, i64>(3)?.to_string(),
        pay_period: row.try_get(4)?,
        hours_per_week: row.try_get(5)?,
        bonus_amount: digits(6)?,
        bonus_percent: row.try_get(7)?,
        sign_on: digits(8)?,
        equity_grant: digits(9)?,
        equity_years: row.try_get(10)?,
        equity_note: row.try_get(11)?,
        location: row.try_get(12)?,
        remote: row.try_get(13)?,
        pto_days: row.try_get(14)?,
        start_date: row.try_get::<_, Option<At>>(15)?.map(day_key),
        deadline: row.try_get::<_, Option<At>>(16)?.map(day_key),
        notes: row.try_get(17)?,
        state: row.try_get(18)?,
        revisions: if revisions.as_array().is_some() { revisions } else { Json::Array(Vec::new()) },
        created_at: row.try_get(20)?,
        updated_at: row.try_get(21)?,
        company: row.try_get(22)?,
        title: row.try_get(23)?,
        posting_pay: pay,
    })
}

impl Offer {
    pub fn parts(&self) -> OfferParts<'_> {
        let number = |text: &Option<String>| text.as_deref().map(js::number);
        OfferParts {
            company: &self.company,
            title: &self.title,
            state: &self.state,
            currency: &self.currency,
            base_pay: js::number(&self.base_pay),
            pay_period: &self.pay_period,
            hours_per_week: self.hours_per_week,
            bonus_amount: number(&self.bonus_amount),
            bonus_percent: self.bonus_percent,
            sign_on: number(&self.sign_on),
            equity_grant: number(&self.equity_grant),
            equity_years: self.equity_years,
            location: self.location.as_deref(),
            remote: self.remote.as_deref(),
            pto_days: self.pto_days,
            start_date: self.start_date.as_deref(),
            deadline: self.deadline.as_deref(),
            notes: self.notes.as_deref(),
        }
    }

    fn amounts(&self) -> Amounts {
        Amounts {
            currency: self.currency.clone(),
            base_pay: self.base_pay.clone(),
            pay_period: self.pay_period.clone(),
            hours_per_week: self.hours_per_week.map(i64::from),
            bonus_amount: self.bonus_amount.clone(),
            bonus_percent: self.bonus_percent.map(i64::from),
            sign_on: self.sign_on.clone(),
            equity_grant: self.equity_grant.clone(),
            equity_years: self.equity_years.map(i64::from),
        }
    }
}

/// What the CSV of offers says of one.
pub struct OfferParts<'a> {
    pub company: &'a str,
    pub title: &'a str,
    pub state: &'a str,
    pub currency: &'a str,
    pub base_pay: f64,
    pub pay_period: &'a str,
    pub hours_per_week: Option<i32>,
    pub bonus_amount: Option<f64>,
    pub bonus_percent: Option<i32>,
    pub sign_on: Option<f64>,
    pub equity_grant: Option<f64>,
    pub equity_years: Option<i32>,
    pub location: Option<&'a str>,
    pub remote: Option<&'a str>,
    pub pto_days: Option<i32>,
    pub start_date: Option<&'a str>,
    pub deadline: Option<&'a str>,
    pub notes: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    application_id: String,
    company: String,
    title: String,
}

#[derive(Serialize)]
struct Still {
    id: String,
    company: String,
    title: String,
    status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offers {
    offers: Vec<Offer>,
    pending: Vec<Waiting>,
    open_applications: Vec<Still>,
}

async fn list(ctx: Ctx, (): ()) -> Result<reply::Json<Offers>, Fail> {
    let me = &ctx.me()?.id;
    let offers = format!(r#"{OFFERS} where o."userId" = $1 order by o."createdAt" desc, o.id limit 50"#);
    let of = |only: &str| {
        format!(
            r#"select a.id, c.name, j.title, a.status::text from ladder_application a
            join ladder_job j on j.id = a."jobId" join ladder_company c on c.id = j."companyId"
            where a."userId" = $1 and {only} order by a."updatedAt" desc, a.id limit 200"#
        )
    };
    let pending =
        of(r#"a.status = 'offer' and not exists (select 1 from ladder_offer o where o."applicationId" = a.id)"#);
    let open = of("a.status not in ('rejected', 'withdrawn')");
    let args: [&dyn Arg; 1] = [me];
    let (offers, pending, open) = tokio::try_join!(
        ctx.db.all("ladderOffer.own", &offers, &args),
        ctx.db.all("ladderApplication.pending", &pending, &args),
        ctx.db.all("ladderApplication.open", &open, &args),
    )?;
    let pending = pending
        .iter()
        .map(|row| Ok(Waiting { application_id: row.try_get(0)?, company: row.try_get(1)?, title: row.try_get(2)? }));
    let open = open.iter().map(|row| {
        Ok(Still { id: row.try_get(0)?, company: row.try_get(1)?, title: row.try_get(2)?, status: row.try_get(3)? })
    });
    Ok(reply::Json(Offers {
        offers: offers.iter().map(offer).collect::<Result<_, _>>()?,
        pending: pending.collect::<Result<_, Fail>>()?,
        open_applications: open.collect::<Result<_, Fail>>()?,
    }))
}

#[derive(Serialize)]
struct One {
    offer: Offer,
}

async fn one_of_mine(ctx: &Ctx, id: &str, user: &str) -> Result<Option<(Offer, Option<At>)>, Fail> {
    let sql = format!(r#"{OFFERS} where o.id = $1 and o."userId" = $2 limit 1"#);
    let row = ctx.db.one("ladderOffer.find", &sql, &[&id, &user]).await?;
    row.map(|row| Ok((offer(&row)?, row.try_get(27)?))).transpose()
}

async fn in_tx(tx: &Tx, id: &str) -> Result<Offer, Fail> {
    let sql = format!("{OFFERS} where o.id = $1");
    let row = tx.one("ladderOffer.written", &sql, &[&id]).await?;
    offer(&row.ok_or_else(|| Fail::broke("the offer is gone"))?)
}

/// The follow-up date a deadline asks for: the day before it, never before today, unless there is an earlier one that
/// is not yet past. None to leave it as it is.
fn follow_up(deadline: At, existing: Option<At>, now: At) -> Option<At> {
    let day = |at: At| at.0.div_euclid(DAY);
    let today = day(now);
    let candidate = (day(deadline) - 1).max(today);
    if existing.is_some_and(|existing| (today..=candidate).contains(&day(existing))) {
        return None;
    }
    Some(At(candidate * DAY))
}

async fn write_follow_up(
    tx: &Tx,
    application: &str,
    deadline: Option<At>,
    existing: Option<At>,
    now: At,
) -> Result<(), Fail> {
    let Some(next) = deadline.and_then(|deadline| follow_up(deadline, existing, now)) else { return Ok(()) };
    let sql = r#"update ladder_application set "followUpDate" = $2, "updatedAt" = $3 where id = $1"#;
    tx.all("ladderApplication.followUp", sql, &[&application, &next, &now]).await?;
    Ok(())
}

/// An entry in an application's history.
async fn event(
    tx: &Tx,
    application: &str,
    user: &str,
    kind: &str,
    from: Option<&str>,
    to: Option<&str>,
    now: At,
) -> Result<(), Fail> {
    let sql = r#"insert into ladder_application_event
        (id, "applicationId", "userId", type, "fromStatus", "toStatus", "createdAt")
        values ($1, $2, $3, $4, $5::text::"LadderApplicationStatus", $6::text::"LadderApplicationStatus", $7)"#;
    let args: [&dyn Arg; 7] = [&crate::id::cuid(), &application, &user, &kind, &from, &to, &now];
    tx.all("ladderApplicationEvent.create", sql, &args).await?;
    Ok(())
}

struct New {
    application: String,
    said: Said,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let application = fields.must("applicationId", text(1..=100))?.to_owned();
        let said = Said::read(fields)?;
        if !said.whole() {
            return Err(Invalid::Body);
        }
        Ok(New { application, said })
    }
}

async fn record(ctx: Ctx, new: New) -> Result<reply::Json<One>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let sql = r#"select a."followUpDate", exists (select 1 from ladder_offer o where o."applicationId" = a.id)
        from ladder_application a where a.id = $1 and a."userId" = $2 limit 1"#;
    let row = ctx.db.one("ladderApplication.forOffer", sql, &[&new.application, me]).await?;
    let row = row.ok_or_else(|| refused(404, "Application not found"))?;
    let existing: Option<At> = row.try_get(0)?;
    if row.try_get(1)? {
        return Err(refused(409, "This application already has an offer"));
    }
    let empty = Amounts {
        currency: String::new(),
        base_pay: String::new(),
        pay_period: String::new(),
        hours_per_week: None,
        bonus_amount: None,
        bonus_percent: None,
        sign_on: None,
        equity_grant: None,
        equity_years: None,
    };
    if let Some(problem) = new.said.over(&empty).problem() {
        return Err(refused(400, problem));
    }
    let sql = r#"select count(*) from ladder_offer where "userId" = $1"#;
    let count = ctx.db.one("ladderOffer.count", sql, &[me]).await?;
    let count: i64 = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if count >= MOST_OFFERS {
        return Err(refused(409, "You can keep 50 offers. Delete one first."));
    }

    let id = crate::id::cuid();
    let mut insert = Sql::default();
    let mut columns = new.said.set(&mut insert)?;
    columns.push(("id", insert.arg(id.clone())));
    columns.push((r#""userId""#, insert.arg(me.clone())));
    columns.push((r#""applicationId""#, insert.arg(new.application.clone())));
    columns.push((r#""createdAt""#, insert.arg(now)));
    columns.push((r#""updatedAt""#, insert.arg(now)));
    let (names, places): (Vec<_>, Vec<_>) = columns.into_iter().unzip();
    insert.text =
        format!("insert into ladder_offer ({}) values ({}) returning id", names.join(", "), places.join(", "));

    let tx = ctx.db.begin().await?;
    tx_all(&tx, "ladderOffer.create", &insert).await?;
    event(&tx, &new.application, me, "offer_recorded", None, None, now).await?;
    write_follow_up(&tx, &new.application, new.said.deadline.flatten(), existing, now).await?;
    let offer = in_tx(&tx, &id).await?;
    tx.commit().await?;
    Ok(reply::Json(One { offer }))
}

/// A statement that varies, inside a transaction.
async fn tx_all(tx: &Tx, name: &'static str, sql: &Sql) -> Result<Vec<Row>, Fail> {
    tx.all(name, &sql.text, &sql.args()).await
}

struct Patch(Said);

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Patch(Said::read(object(given.body)?)?))
    }
}

#[derive(Serialize)]
struct Revision<'a> {
    at: At,
    previous: &'a Amounts,
}

async fn update(ctx: Ctx, Patch(patch): Patch) -> Result<reply::Json<One>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let found = one_of_mine(&ctx, ctx.param("id"), me).await?;
    let (stored, follow) = found.ok_or_else(|| refused(404, "Offer not found"))?;
    if stored.state != "open" {
        return Err(refused(409, "This offer has already been decided"));
    }
    let before = stored.amounts();
    let after = patch.over(&before);
    if let Some(problem) = after.problem() {
        return Err(refused(400, problem));
    }
    let mut sql = Sql::default();
    let mut set = patch.set(&mut sql)?;
    if before != after {
        // The amounts before this change, and when. The newest twenty stay.
        let revision = js::stringify(&Revision { at: now, previous: &before })?;
        let mut all = stored.revisions.as_array().unwrap_or_default().to_vec();
        all.push(Json::parse(&revision).ok_or_else(|| Fail::broke("not JSON"))?);
        let drop = all.len().saturating_sub(20);
        all.drain(..drop);
        set.push(("revisions", sql.arg(Json::Array(all))));
    }
    // With nothing to change, Node writes nothing, and the time of the last change stays.
    if set.is_empty() {
        return Ok(reply::Json(One { offer: stored }));
    }
    set.push((r#""updatedAt""#, sql.arg(now)));
    let id = sql.arg(stored.id.clone());
    let set: Vec<String> = set.into_iter().map(|(name, place)| format!("{name} = {place}")).collect();
    sql.text = format!("update ladder_offer set {} where id = {id} returning id", set.join(", "));

    let tx = ctx.db.begin().await?;
    if tx_all(&tx, "ladderOffer.update", &sql).await?.is_empty() {
        return Err(Fail::broke("the offer is gone"));
    }
    write_follow_up(&tx, &stored.application_id, patch.deadline.flatten(), follow, now).await?;
    let offer = in_tx(&tx, &stored.id).await?;
    tx.commit().await?;
    Ok(reply::Json(One { offer }))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<reply::Json<Done>, Fail> {
    let sql = r#"delete from ladder_offer where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("ladderOffer.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Err(refused(404, "Offer not found"));
    }
    Ok(reply::Json(Done { ok: true }))
}

struct Decision {
    accept: bool,
    withdraw: Vec<String>,
}

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Decision {
            accept: fields.must("decision", one_of(&["accept", "decline"]))? == "accept",
            withdraw: fields
                .must("withdrawApplicationIds", array(0..=200, |id| text(1..=100)(id).map(str::to_owned)))?,
        })
    }
}

#[derive(Serialize)]
struct Decided {
    offer: Offer,
    withdrawn: usize,
}

async fn decide(ctx: Ctx, decision: Decision) -> Result<reply::Json<Decided>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let found = one_of_mine(&ctx, ctx.param("id"), me).await?;
    let (stored, _) = found.ok_or_else(|| refused(404, "Offer not found"))?;
    if stored.state != "open" {
        return Err(refused(409, "This offer has already been decided"));
    }
    let state = r#"update ladder_offer set state = $2, "updatedAt" = $3 where id = $1 returning id"#;
    if !decision.accept {
        let tx = ctx.db.begin().await?;
        if tx.all("ladderOffer.decline", state, &[&stored.id, &"declined", &now]).await?.is_empty() {
            return Err(Fail::broke("the offer is gone"));
        }
        let offer = in_tx(&tx, &stored.id).await?;
        tx.commit().await?;
        return Ok(reply::Json(Decided { offer, withdrawn: 0 }));
    }

    // Only the ticked ones that are the member's own, still open, and not this one.
    let ticked: Vec<&String> = decision.withdraw.iter().filter(|id| **id != stored.application_id).collect();
    let ticked: Vec<String> = ticked.into_iter().cloned().collect();
    let sql = r#"select id, status::text from ladder_application
        where id = any($1) and "userId" = $2 and status not in ('rejected', 'withdrawn')"#;
    let targets = if ticked.is_empty() {
        Vec::new()
    } else {
        ctx.db.all("ladderApplication.ticked", sql, &[&ticked, me]).await?
    };
    let targets = targets.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?)));
    let targets = targets.collect::<Result<Vec<(String, String)>, Fail>>()?;
    let ids: Vec<String> = targets.iter().map(|(id, _)| id.clone()).collect();

    let tx = ctx.db.begin().await?;
    if tx.all("ladderOffer.accept", state, &[&stored.id, &"accepted", &now]).await?.is_empty() {
        return Err(Fail::broke("the offer is gone"));
    }
    let sql = r#"update ladder_application set status = 'offer', outcome = 'accepted', "updatedAt" = $2
        where id = $1 returning id"#;
    if tx.all("ladderApplication.accept", sql, &[&stored.application_id, &now]).await?.is_empty() {
        return Err(Fail::broke("the application is gone"));
    }
    event(&tx, &stored.application_id, me, "offer_accepted", None, None, now).await?;
    if !targets.is_empty() {
        let sql = r#"update ladder_application set status = 'withdrawn', "updatedAt" = $3
            where id = any($1) and "userId" = $2"#;
        tx.all("ladderApplication.withdraw", sql, &[&ids, me, &now]).await?;
        let sql = r#"update ladder_offer set state = 'declined', "updatedAt" = $3
            where "applicationId" = any($1) and "userId" = $2 and state = 'open'"#;
        tx.all("ladderOffer.declineOthers", sql, &[&ids, me, &now]).await?;
        for (id, from) in &targets {
            event(&tx, id, me, "status_changed", Some(from), Some("withdrawn"), now).await?;
        }
    }
    let offer = in_tx(&tx, &stored.id).await?;
    tx.commit().await?;
    Ok(reply::Json(Decided { offer, withdrawn: targets.len() }))
}

/* ---------------------------------------------------------------- own jobs */

/// `LADDER_OWN_JOB_LIMIT`.
const MOST_JOBS: i64 = 300;

/// `\s+` as one space, and none at the ends.
fn collapsed(text: &str) -> String {
    text.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

fn is_word(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// Where a requisition's number that begins at `at` ends: `[…]`, `(r-12)`, or `r12345` as a word.
fn noise(chars: &[char], at: usize) -> Option<usize> {
    let digits = |from: usize| from + chars[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let number = |from: usize| if chars.get(from) == Some(&'-') { from + 1 } else { from };
    match chars[at] {
        '[' => chars[at + 1..].iter().position(|c| *c == ']').map(|end| at + end + 2),
        '(' if chars.get(at + 1) == Some(&'r') => {
            let from = number(at + 2);
            let end = digits(from);
            (end > from && chars.get(end) == Some(&')')).then_some(end + 1)
        }
        'r' if at == 0 || !is_word(chars.get(at - 1)) => {
            let from = number(at + 1);
            let end = digits(from);
            (end >= from + 4 && !is_word(chars.get(end))).then_some(end)
        }
        _ => None,
    }
}

/// `normalizeTitle`.
fn title_key(title: &str) -> String {
    let chars: Vec<char> = title.to_lowercase().chars().collect();
    let mut kept = String::new();
    let mut at = 0;
    while at < chars.len() {
        if let Some(end) = noise(&chars, at) {
            kept.push(' ');
            at = end;
        } else {
            let c = chars[at];
            if c != '\'' {
                kept.push(if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' });
            }
            at += 1;
        }
    }
    collapsed(&kept)
}

/// The link as it is stored: `http` or `https`, without credentials. It is never fetched.
fn link(text: &str) -> Option<String> {
    let text = js::trim(text);
    if text.is_empty() || js::len(text) > 2000 {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    let web = matches!(url.scheme(), "https" | "http");
    (web && url.username().is_empty() && url.password().is_none_or(str::is_empty)).then(|| url.to_string())
}

struct Job {
    title: String,
    company: String,
    link: Option<String>,
    location: Option<String>,
    remote: &'static str,
    employment: &'static str,
    deadline: Option<At>,
    min: Option<i32>,
    max: Option<i32>,
    period: &'static str,
    currency: String,
}

/// A figure on the annual axis: 2,080 hours, 12 months.
fn annual(amount: i32, period: &str) -> i64 {
    i64::from(amount)
        * match period {
            "hour" => 2080,
            "month" => 12,
            _ => 1,
        }
}

/// `.nullish()`: None for `null` and for what is not there.
fn nullish<'a, T>(
    fields: Fields<'a>,
    name: &str,
    read: impl FnOnce(&'a Json) -> Result<T, No>,
) -> Result<Option<T>, No> {
    fields.get(name).filter(|value| !value.is_null()).map(read).transpose()
}

fn string(value: &Json) -> Result<&str, No> {
    value.as_str().ok_or(No)
}

fn line(most: usize) -> impl Fn(&Json) -> Result<String, No> {
    move |value| Some(collapsed(string(value)?)).filter(|line| (1..=most).contains(&js::len(line))).ok_or(No)
}

impl Job {
    fn read(body: &Json) -> Result<Job, No> {
        let fields = object(body)?;
        let link = match nullish(fields, "link", string)?.filter(|text| !text.is_empty()) {
            None => None,
            Some(text) => Some(link(text).ok_or(No)?),
        };
        let location = match nullish(fields, "location", string)?.filter(|text| !text.is_empty()) {
            None => None,
            Some(text) => Some(Some(collapsed(text)).filter(|line| js::len(line) <= 160).ok_or(No)?),
        };
        // Noon, so it falls on that date in every time zone. From 2000 on, as text.
        let deadline = nullish(fields, "deadline", |value| {
            let text = string(value)?;
            let midnight = parse_day(text).filter(|_| &text[..4] >= "2000").ok_or(No)?;
            Ok(midnight.plus(DAY / 2))
        })?;
        let pay = |name| Ok::<_, No>(nullish(fields, name, integer(0..=10_000_000))?.map(|pay| pay as i32));
        let currency = fields.maybe("payCurrency", string)?.unwrap_or("USD");
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(No);
        }
        let job = Job {
            title: fields.must("title", line(160))?,
            company: fields.must("company", line(120))?,
            link,
            location,
            remote: fields.maybe("remoteStatus", one_of(&["onsite", "hybrid", "remote_us"]))?.unwrap_or("onsite"),
            employment: fields.maybe("employmentType", one_of(&["internship", "full_time"]))?.unwrap_or("internship"),
            deadline,
            min: pay("payMin")?,
            max: pay("payMax")?,
            period: fields.maybe("payPeriod", one_of(PERIODS))?.unwrap_or("year"),
            currency: currency.to_ascii_uppercase(),
        };
        let ordered = job.min.zip(job.max).is_none_or(|(min, max)| min <= max);
        let fits = [job.min, job.max].iter().flatten().all(|pay| annual(*pay, job.period) <= 2_000_000_000);
        if ordered && fits { Ok(job) } else { Err(No) }
    }

    /// The columns a typed job maps to, each with its place in `sql`.
    fn columns(&self, sql: &mut Sql) -> Vec<(&'static str, String)> {
        let pay = self.min.or(self.max).zip(self.max.or(self.min));
        let program = if self.employment == "internship" { "internship" } else { "entry_level" };
        let url = self.link.clone().unwrap_or_default();
        let kind = |place: String, kind: &str| format!("{place}::text::\"{kind}\"");
        vec![
            ("title", sql.arg(self.title.clone())),
            (r#""normalizedTitle""#, sql.arg(title_key(&self.title))),
            (r#""programType""#, kind(sql.arg(program.to_owned()), "LadderProgramType")),
            (r#""locationRaw""#, sql.arg(self.location.clone())),
            (r#""remoteStatus""#, kind(sql.arg(self.remote.to_owned()), "LadderRemoteStatus")),
            (r#""employmentType""#, kind(sql.arg(self.employment.to_owned()), "LadderEmploymentType")),
            (r#""applicationDeadline""#, sql.arg(self.deadline)),
            (r#""sourceUrl""#, sql.arg(url.clone())),
            (r#""originalPostingUrl""#, sql.arg(url)),
            (r#""compensationMin""#, sql.arg(pay.map(|(low, _)| low))),
            (r#""compensationMax""#, sql.arg(pay.map(|(_, high)| high))),
            (r#""compensationCurrency""#, sql.arg(pay.map(|_| self.currency.clone()))),
            (r#""compensationInterval""#, sql.arg(pay.map(|_| self.period.to_owned()))),
            (r#""payMinAnnual""#, sql.arg(pay.map(|(low, _)| annual(low, self.period) as i32))),
            (r#""payMaxAnnual""#, sql.arg(pay.map(|(_, high)| annual(high, self.period) as i32))),
            (r#""payCurrency""#, sql.arg(pay.map(|_| self.currency.clone()))),
            (r#""payPeriod""#, sql.arg(pay.map(|_| self.period.to_owned()))),
        ]
    }
}

impl Input for Job {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Job::read(given.body)?)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JobView {
    id: String,
    title: String,
    company: String,
    own_company: bool,
    link: Option<String>,
    location: Option<String>,
    remote_status: String,
    employment_type: String,
    deadline: Option<String>,
    pay_min: Option<i32>,
    pay_max: Option<i32>,
    pay_period: String,
    pay_currency: String,
    created_at: At,
}

async fn view(tx: &Tx, id: &str) -> Result<JobView, Fail> {
    let sql = r#"select j.id, j.title, c.name, c."ownerId" is not null, j."originalPostingUrl", j."locationRaw",
        j."remoteStatus"::text, j."employmentType"::text, j."applicationDeadline", j."compensationMin",
        j."compensationMax", j."payPeriod", j."payCurrency", j."discoveredAt"
        from ladder_job j join ladder_company c on c.id = j."companyId" where j.id = $1"#;
    let row = tx.one("ladderJob.view", sql, &[&id]).await?.ok_or_else(|| Fail::broke("the job is gone"))?;
    let url: String = row.try_get(4)?;
    Ok(JobView {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        company: row.try_get(2)?,
        own_company: row.try_get(3)?,
        link: Some(url).filter(|url| !url.is_empty()),
        location: row.try_get(5)?,
        remote_status: row.try_get(6)?,
        employment_type: row.try_get(7)?,
        deadline: row.try_get::<_, Option<At>>(8)?.map(day_key),
        pay_min: row.try_get(9)?,
        pay_max: row.try_get(10)?,
        pay_period: row.try_get::<_, Option<String>>(11)?.unwrap_or_else(|| "year".to_owned()),
        pay_currency: row.try_get::<_, Option<String>>(12)?.unwrap_or_else(|| "USD".to_owned()),
        created_at: row.try_get(13)?,
    })
}

/// `refusalBody`.
fn refusal(status: u16, code: &str, text: &str) -> Fail {
    Reply::code(status, code, text).into()
}

fn no_such_job() -> Fail {
    refusal(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

/// The member's changes to their jobs take turns: the cap is a check and then an insert.
async fn lock(tx: &Tx, user: &str) -> Result<(), Fail> {
    let sql = "select pg_advisory_xact_lock(hashtext($1))";
    tx.all("ladderOwnJob.lock", sql, &[&format!("ladder-own-job:{user}")]).await?;
    Ok(())
}

/// A catalogue company the typed name matches, else the member's own row for it.
async fn resolve_company(tx: &Tx, user: &str, name: &str) -> Result<String, Fail> {
    let normalized = company_name(name);
    let sql = r#"select id from ladder_company where "normalizedName" = $1 and "ownerId" is null limit 1"#;
    if let Some(row) = tx.one("ladderCompany.named", sql, &[&normalized]).await? {
        return Ok(row.try_get(0)?);
    }
    let plain = if normalized.is_empty() { js::trim(name).to_lowercase() } else { normalized };
    let key = format!("own:{user}:{plain}");
    let find = r#"select id from ladder_company where "normalizedName" = $1 limit 1"#;
    if let Some(row) = tx.one("ladderCompany.own", find, &[&key]).await? {
        return Ok(row.try_get(0)?);
    }
    // `enabled: false` keeps an own company out of every catalogue filter.
    let sql = r#"insert into ladder_company
        (id, name, "normalizedName", industry, "firmType", enabled, "ownerId", "createdAt")
        values ($1, $2, $3, 'Other', 'other', false, $4, $5) on conflict ("normalizedName") do nothing returning id"#;
    let args: [&dyn Arg; 5] = [&crate::id::cuid(), &name, &key, &user, &At::now()];
    let row = match tx.one("ladderCompany.create", sql, &args).await? {
        Some(row) => Some(row),
        None => tx.one("ladderCompany.own", find, &[&key]).await?,
    };
    Ok(row.ok_or_else(|| Fail::broke("no company"))?.try_get(0)?)
}

/// An own company with no job left is nobody's: its name goes with its last job.
async fn drop_empty_company(tx: &Tx, user: &str, company: &str) -> Result<(), Fail> {
    let sql = r#"delete from ladder_company c where c.id = $1 and c."ownerId" = $2
        and not exists (select 1 from ladder_job j where j."companyId" = c.id)"#;
    tx.all("ladderCompany.drop", sql, &[&company, &user]).await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Added {
    job: JobView,
    application_id: String,
}

async fn create_job(ctx: Ctx, job: Job) -> Result<reply::Json<Added>, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    lock(&tx, me).await?;
    let sql = r#"select count(*) from ladder_job where "ownerId" = $1"#;
    let count = tx.one("ladderJob.ownCount", sql, &[me]).await?;
    let count: i64 = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if count >= MOST_JOBS {
        let body = LimitReached {
            error: "You can track up to 300 jobs you added yourself. Delete one first",
            code: "LADDER_OWN_JOB_LIMIT",
            max: MOST_JOBS,
        };
        return Err(Reply::json(&body)?.status(StatusCode::CONFLICT).into());
    }
    let company = resolve_company(&tx, me, &job.company).await?;
    let id = crate::id::uuid_v4();
    let now = At::now();
    let mut insert = Sql::default();
    let mut columns = job.columns(&mut insert);
    columns.push(("id", insert.arg(id.clone())));
    columns.push((r#""companyId""#, insert.arg(company)));
    columns.push((r#""ownerId""#, insert.arg(me.clone())));
    columns.push((r#""sourcePlatform""#, "'manual'".to_owned()));
    columns.push(("status", "'active'".to_owned()));
    columns.push((r#""dedupeHash""#, insert.arg(format!("own:{id}"))));
    columns.push((r#""discoveredAt""#, insert.arg(now)));
    let (names, places): (Vec<_>, Vec<_>) = columns.into_iter().unzip();
    insert.text = format!("insert into ladder_job ({}) values ({})", names.join(", "), places.join(", "));
    tx_all(&tx, "ladderJob.createOwn", &insert).await?;
    let sql = r#"insert into ladder_user_prefs (id, "userId") values ($1, $2) on conflict ("userId") do nothing"#;
    tx.all("ladderUserPrefs.ensure", sql, &[&crate::id::cuid(), me]).await?;
    let application = crate::id::cuid();
    let sql = r#"insert into ladder_application (id, "userId", "jobId", status, "createdAt", "updatedAt")
        values ($1, $2, $3, 'not_applied', $4, $4)"#;
    tx.all("ladderApplication.create", sql, &[&application, me, &id, &now]).await?;
    let data = Json::parse(br#"{"fields":["created"],"source":"own_job"}"#).unwrap_or(Json::Null);
    let sql = r#"insert into ladder_application_event (id, "applicationId", "userId", type, data, "createdAt")
        values ($1, $2, $3, 'application_updated', $4, $5)"#;
    tx.all("ladderApplicationEvent.create", sql, &[&crate::id::cuid(), &application, me, &data, &now]).await?;
    let job = view(&tx, &id).await?;
    tx.commit().await?;
    Ok(reply::Json(Added { job, application_id: application }))
}

#[derive(Serialize)]
struct LimitReached {
    error: &'static str,
    code: &'static str,
    max: i64,
}

/// The company of a job of theirs.
async fn company_of(tx: &Tx, id: &str, user: &str) -> Result<String, Fail> {
    let sql = r#"select "companyId" from ladder_job where id = $1 and "ownerId" = $2 limit 1"#;
    Ok(tx.one("ladderJob.own", sql, &[&id, &user]).await?.ok_or_else(no_such_job)?.try_get(0)?)
}

#[derive(Serialize)]
struct Changed {
    job: JobView,
}

async fn update_job(ctx: Ctx, job: Job) -> Result<reply::Json<Changed>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    lock(&tx, me).await?;
    let before = company_of(&tx, id, me).await?;
    let company = resolve_company(&tx, me, &job.company).await?;
    let mut sql = Sql::default();
    let mut columns = job.columns(&mut sql);
    columns.push((r#""companyId""#, sql.arg(company.clone())));
    let set: Vec<String> = columns.into_iter().map(|(name, place)| format!("{name} = {place}")).collect();
    let (of, owner) = (sql.arg(id.to_owned()), sql.arg(me.clone()));
    sql.text =
        format!(r#"update ladder_job set {} where id = {of} and "ownerId" = {owner} returning id"#, set.join(", "));
    if tx_all(&tx, "ladderJob.updateOwn", &sql).await?.is_empty() {
        return Err(no_such_job());
    }
    // An own job is never scraped, so the member's application carries the change (the calendar reads it).
    let sql = r#"update ladder_application set "updatedAt" = $3 where "jobId" = $1 and "userId" = $2"#;
    tx.all("ladderApplication.touch", sql, &[&id, me, &At::now()]).await?;
    if before != company {
        drop_empty_company(&tx, me, &before).await?;
    }
    let job = view(&tx, id).await?;
    tx.commit().await?;
    Ok(reply::Json(Changed { job }))
}

/// Deletes the job; its application, events and offer go with it.
async fn delete_job(ctx: Ctx, (): ()) -> Result<reply::Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    lock(&tx, me).await?;
    let company = company_of(&tx, id, me).await?;
    let sql = r#"delete from ladder_job where id = $1 and "ownerId" = $2 returning id"#;
    if tx.all("ladderJob.deleteOwn", sql, &[&id, me]).await?.is_empty() {
        return Err(no_such_job());
    }
    drop_empty_company(&tx, me, &company).await?;
    tx.commit().await?;
    Ok(reply::Json(Done { ok: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // What `normalizeTitle` and `followUpForDeadline` give for the same.
    #[test]
    fn a_title_is_keyed_and_a_day_read_as_node_does() {
        for (title, key) in [
            ("Analyst [NYC] (R-12) R12345", "analyst"),
            ("R-2024x Intern's (r12", "r 2024x interns r12"),
            ("SR1234 r123 [open", "sr1234 r123 open"),
        ] {
            assert_eq!(title_key(title), key, "{title}");
        }
        assert!(
            parse_day("2026-02-28").is_some() && parse_day("2026-02-29").is_none() && parse_day("0099-01-01").is_none()
        );
        let at = |day: &str| parse_day(day).unwrap();
        let now = at("2026-03-10").plus(5000);
        assert_eq!(follow_up(at("2026-03-20"), None, now), Some(at("2026-03-19")));
        assert_eq!(follow_up(at("2026-03-01"), None, now), Some(at("2026-03-10")));
        assert_eq!(follow_up(at("2026-03-20"), Some(at("2026-03-12")), now), None);
        assert_eq!(follow_up(at("2026-03-20"), Some(at("2026-03-09")), now), Some(at("2026-03-19")));
    }
}
