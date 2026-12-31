//! Coins: `lib/economy/ledger-core.ts` with its guards, and `lib/coins.server.ts`. The only place `user_profile.coins`
//! changes. A balance is checked in the `WHERE` of the statement that takes from it, never before it.
//!
//! An endpoint moves coins inside its own transaction, so they move with the rest of what it does or not at all:
//!
//! ```ignore
//! let tx = ctx.db.begin().await?;
//! let paid = coins::debit(&tx, &me.id, price, Move::new(Kind::Purchase).note("A hat").key(&key)).await?;
//! if !paid.replayed { /* hand over the hat */ }
//! tx.commit().await?;
//! ```
//!
//! **On an error, let the transaction go**: it cannot be committed after one. A repeated key met inside the caller's own
//! transaction is such an error too (Node rethrows it), since what the caller wrote beside it must not stay.

use serde::Serialize;

use crate::App;
use crate::db::Tx;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::reply::Reply;

/// Not a rule of the shop: an amount that is no plausible number of coins fails loudly.
pub const MAX_TRANSACTION: i64 = 10_000_000_000_000;
/// What a new profile holds.
pub const STARTING_BALANCE: i64 = 10;

const DAY: i64 = 86_400_000;
const RECOVERY_HOLD_MS: i64 = 3 * DAY;

/// `CoinTxnType`: what a row of the ledger was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tip,
    Gift,
    Purchase,
    Reward,
    Admin,
    Membership,
    Market,
    Wager,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Tip => "TIP",
            Kind::Gift => "GIFT",
            Kind::Purchase => "PURCHASE",
            Kind::Reward => "REWARD",
            Kind::Admin => "ADMIN",
            Kind::Membership => "MEMBERSHIP",
            Kind::Market => "MARKET",
            Kind::Wager => "WAGER",
        }
    }

    /// Counts against the monthly budget a member set (`SPEND_TYPES`).
    fn is_spending(self) -> bool {
        matches!(self, Kind::Purchase | Kind::Tip | Kind::Gift | Kind::Membership | Kind::Market)
    }
}

/// `LedgerOptions`: what the row says, and the key that makes a repeat do nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Move<'a> {
    /// None is `REWARD` for a credit, `PURCHASE` for a debit, `TIP` for a transfer.
    pub kind: Option<Kind>,
    pub note: Option<&'a str>,
    pub entity_type: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    /// Built from something stable about the request. Reusing one reports `replayed` and moves nothing.
    pub key: Option<&'a str>,
    /// The debit pays for what another member ends up with, so the hold after a password reset refuses it.
    pub to_member: bool,
}

impl<'a> Move<'a> {
    pub fn new(kind: Kind) -> Move<'a> {
        Move { kind: Some(kind), ..Move::default() }
    }

    pub fn note(mut self, note: &'a str) -> Self {
        self.note = Some(note);
        self
    }

    pub fn about(mut self, entity_type: &'a str, entity_id: &'a str) -> Self {
        self.entity_type = Some(entity_type);
        self.entity_id = Some(entity_id);
        self
    }

    /// A kind of thing with no id of its own.
    pub fn about_type(mut self, entity_type: &'a str) -> Self {
        self.entity_type = Some(entity_type);
        self
    }

    pub fn key(mut self, key: &'a str) -> Self {
        self.key = Some(key);
        self
    }

    pub fn to_member(mut self) -> Self {
        self.to_member = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    /// Coins moved in this call.
    pub applied: bool,
    /// An earlier call with this key had done it.
    pub replayed: bool,
    /// The ledger's row, the earlier one for a replay.
    pub transaction: Option<String>,
}

#[derive(Debug)]
pub enum Error {
    /// `InsufficientFundsError`: the endpoint says it in its own words. Left to `?` it is the 500 it is in Node.
    Insufficient { required: i64 },
    /// `InvalidAmountError`.
    Invalid(i64),
    /// A guard refused (`RECOVERY_HOLD`, `SELF_EXCLUDED`, `COOL_OFF_ACTIVE`, `STAKE_LIMIT_REACHED`,
    /// `SPEND_BUDGET_REACHED`, thrown as Node throws them), or the database did.
    Fail(Fail),
}

impl From<Fail> for Error {
    fn from(fail: Fail) -> Error {
        Error::Fail(fail)
    }
}

impl From<Error> for Fail {
    fn from(error: Error) -> Fail {
        match error {
            Error::Insufficient { .. } => Fail::broke("INSUFFICIENT_COINS"),
            Error::Invalid(amount) => Fail::broke(format_args!("Invalid coin amount: {amount}")),
            Error::Fail(fail) => fail,
        }
    }
}

#[derive(Serialize)]
struct Thrown<D: Serialize> {
    error: &'static str,
    code: &'static str,
    detail: D,
}

#[derive(Serialize)]
struct Until {
    until: String,
}

/// An `AppError` of `lib/errors/codes.ts`, all of which are 403 here.
fn refuse<D: Serialize>(code: &'static str, error: &'static str, detail: D) -> Error {
    match Reply::json(&Thrown { error, code, detail }) {
        Ok(reply) => Error::Fail(Fail::Thrown(Box::new(reply.status(http::StatusCode::FORBIDDEN)))),
        Err(fail) => Error::Fail(fail),
    }
}

/// An instant as `toISOString` writes it.
fn iso(at: At) -> Result<String, Fail> {
    let quoted = js::stringify(&at)?;
    Ok(String::from_utf8_lossy(&quoted).trim_matches('"').to_owned())
}

fn assert_amount(amount: i64) -> Result<(), Error> {
    if amount <= 0 || amount > MAX_TRANSACTION {
        return Err(Error::Invalid(amount));
    }
    Ok(())
}

/// The row an earlier call with this key wrote.
async fn earlier(tx: &Tx, key: &str) -> Result<Option<String>, Fail> {
    let row = tx.one("coins.byKey", r#"select id from coin_transaction where "idempotencyKey" = $1"#, &[&key]).await?;
    row.map(|row| row.try_get(0).map_err(Fail::from)).transpose()
}

fn replayed(transaction: String) -> Moved {
    Moved { applied: false, replayed: true, transaction: Some(transaction) }
}

fn applied(transaction: String) -> Moved {
    Moved { applied: true, replayed: false, transaction: Some(transaction) }
}

async fn record(
    tx: &Tx,
    sender: Option<&str>,
    recipient: Option<&str>,
    amount: i64,
    kind: Kind,
    note: Option<&str>,
    entity: (Option<&str>, Option<&str>),
    key: Option<&str>,
) -> Result<String, Fail> {
    let id = id::cuid();
    tx.all(
        "coins.record",
        r#"insert into coin_transaction (id, "senderId", "recipientId", amount, type, note, "entityType", "entityId", "idempotencyKey")
           values ($1, $2, $3, $4, $5::text::"CoinTxnType", $6, $7, $8, $9)"#,
        &[
            &id,
            &sender,
            &recipient,
            &amount,
            &kind.name(),
            &note.map(|note| js::head(note, 280)),
            &entity.0,
            &entity.1,
            &key,
        ],
    )
    .await?;
    Ok(id)
}

/// Makes the profile if there is none, so the guarded update has a row to match.
async fn ensure_profile(tx: &Tx, user: &str) -> Result<(), Fail> {
    tx.all(
        "coins.ensureProfile",
        r#"insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, $3, $4)
           on conflict ("userId") do nothing"#,
        &[&id::cuid(), &user, &STARTING_BALANCE, &At::now()],
    )
    .await?;
    Ok(())
}

/// Creates `amount` coins for `user` (`creditCoins` with `opts.tx`).
pub async fn credit(tx: &Tx, user: &str, amount: i64, opts: Move<'_>) -> Result<Moved, Error> {
    assert_amount(amount)?;
    if let Some(key) = opts.key
        && let Some(found) = earlier(tx, key).await?
    {
        return Ok(replayed(found));
    }
    tx.all(
        "coins.credit",
        r#"insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, $3, $4)
           on conflict ("userId") do update set coins = user_profile.coins + $5, "updatedAt" = $4"#,
        &[&id::cuid(), &user, &(STARTING_BALANCE + amount), &At::now(), &amount],
    )
    .await?;
    let kind = opts.kind.unwrap_or(Kind::Reward);
    let entity = (opts.entity_type, opts.entity_id);
    Ok(applied(record(tx, None, Some(user), amount, kind, opts.note, entity, opts.key).await?))
}

/// `assertNoRecoveryHoldOn`: for three days after a password reset nothing goes to another member.
pub async fn assert_no_recovery_hold(tx: &Tx, user: &str) -> Result<(), Error> {
    let since = At::now().plus(-RECOVERY_HOLD_MS);
    let row = tx
        .one(
            "coins.recovery",
            r#"select "createdAt" from admin_audit_log
               where action = 'account.recovery.completed' and "targetType" = 'user' and "targetId" = $1 and "createdAt" >= $2
               order by "createdAt" desc limit 1"#,
            &[&user, &since],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let recovered: At = row.try_get(0).map_err(Fail::from)?;
    tx.doom();
    Err(refuse(
        "RECOVERY_HOLD",
        "This account's password was reset recently. Coin transfers, payout changes and redemptions are paused for 72 hours.",
        Until { until: iso(recovered.plus(RECOVERY_HOLD_MS))? },
    ))
}

#[derive(Serialize)]
struct Staked {
    cap: i64,
    staked: i64,
    remaining: i64,
}

/// `assertPlayAllowedOn`: the stake a member asked us to refuse (self-exclusion, a break, a daily cap).
pub async fn assert_play_allowed(tx: &Tx, user: &str, amount: i64) -> Result<(), Error> {
    let now = At::now();
    let row = tx
        .one(
            "coins.playLimits",
            r#"select "dailyCoinCap", "selfExcludedUntil", "coolOffUntil", "pendingCap", "pendingCapAt"
               from user_play_limits where "userId" = $1"#,
            &[&user],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let excluded: Option<At> = row.try_get(1).map_err(Fail::from)?;
    if let Some(until) = excluded.filter(|until| until.0 > now.0) {
        tx.doom();
        return Err(refuse(
            "SELF_EXCLUDED",
            "You've excluded yourself from staking coins",
            Until { until: iso(until)? },
        ));
    }
    let cooling: Option<At> = row.try_get(2).map_err(Fail::from)?;
    if let Some(until) = cooling.filter(|until| until.0 > now.0) {
        tx.doom();
        return Err(refuse(
            "COOL_OFF_ACTIVE",
            "You're taking a break from staking coins",
            Until { until: iso(until)? },
        ));
    }
    // A loosening whose time has come counts before anybody has written it down.
    let pending_at: Option<At> = row.try_get(4).map_err(Fail::from)?;
    let cap: Option<i32> = match pending_at.filter(|at| at.0 <= now.0) {
        Some(_) => row.try_get(3).map_err(Fail::from)?,
        None => row.try_get(0).map_err(Fail::from)?,
    };
    let Some(cap) = cap.map(i64::from) else { return Ok(()) };
    let midnight = At(now.0.div_euclid(DAY) * DAY);
    let staked: i64 = tx
        .one(
            "coins.stakedToday",
            r#"select coalesce(sum(amount), 0)::int8 from coin_transaction
               where "senderId" = $1 and type = 'WAGER'::"CoinTxnType" and "createdAt" >= $2"#,
            &[&user, &midnight],
        )
        .await?
        .map_or(Ok(0), |row| row.try_get(0))
        .map_err(Fail::from)?;
    if staked.saturating_add(amount) > cap {
        tx.doom();
        return Err(refuse(
            "STAKE_LIMIT_REACHED",
            "You've reached the limit you set",
            Staked { cap, staked, remaining: (cap - staked).max(0) },
        ));
    }
    Ok(())
}

#[derive(Serialize)]
struct Budget {
    cap: i64,
    spent: i64,
    remaining: i64,
}

/// The first and the last moment of the UTC month, the last one not in it.
fn month(now: At) -> (At, At, String) {
    let (year, month, _) = now.date();
    let start = |year: i64, month: i64| At::parse(&format!("{year:04}-{month:02}-01T00:00:00.000Z"));
    let next = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (start(year, month).unwrap_or(now), start(next.0, next.1).unwrap_or(now), format!("{year}-{month:02}"))
}

/// `assertSpendAllowedOn`: the monthly budget, held under the member's lock so two spends cannot both fit, and the
/// notice at eight tenths of it.
pub async fn assert_spend_allowed(tx: &Tx, user: &str, amount: i64, kind: Kind) -> Result<(), Error> {
    if !kind.is_spending() {
        return Ok(());
    }
    let now = At::now();
    let row = tx
        .one(
            "coins.budget",
            r#"select "monthlySpendCap", "pendingSpendCap", "pendingSpendCapAt", "spendNoticeMonth"
               from user_play_limits where "userId" = $1"#,
            &[&user],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let pending_at: Option<At> = row.try_get(2).map_err(Fail::from)?;
    let cap: Option<i32> = match pending_at.filter(|at| at.0 <= now.0) {
        Some(_) => row.try_get(1).map_err(Fail::from)?,
        None => row.try_get(0).map_err(Fail::from)?,
    };
    let Some(cap) = cap.map(i64::from) else { return Ok(()) };
    let noticed: Option<String> = row.try_get(3).map_err(Fail::from)?;

    tx.all("coins.spendLock", "select pg_advisory_xact_lock(hashtext($1))", &[&format!("spend:{user}")]).await?;

    let (start, end, month) = month(now);
    let spent: i64 = tx
        .one(
            "coins.spentThisMonth",
            r#"select coalesce(sum(amount), 0)::int8 from coin_transaction
               where "senderId" = $1 and type in ('PURCHASE', 'TIP', 'GIFT', 'MEMBERSHIP', 'MARKET')
               and "createdAt" >= $2 and "createdAt" < $3"#,
            &[&user, &start, &end],
        )
        .await?
        .map_or(Ok(0), |row| row.try_get(0))
        .map_err(Fail::from)?;
    let after = spent.saturating_add(amount);
    if after > cap {
        tx.doom();
        return Err(refuse(
            "SPEND_BUDGET_REACHED",
            "This would go over your monthly budget",
            Budget { cap, spent, remaining: (cap - spent).max(0) },
        ));
    }
    let line = cap * 80;
    if noticed.as_deref() != Some(month.as_str()) && spent * 100 < line && after * 100 >= line {
        let claimed = tx
            .all(
                "coins.claimNotice",
                r#"update user_play_limits set "spendNoticeMonth" = $2, "updatedAt" = $3
                   where "userId" = $1 and ("spendNoticeMonth" is null or "spendNoticeMonth" <> $2) returning 1"#,
                &[&user, &month, &now],
            )
            .await?;
        if !claimed.is_empty() {
            tx.all(
                "coins.budgetNotice",
                r#"insert into notification (id, "userId", type, "entityType", "entityId", preview, "previewKey", "previewParams", link)
                   values ($1, $2, 'SYSTEM', 'spend-budget', $3, 'You have used 80% of your spending budget', 'spend-budget-80', '{}', '/wallet')"#,
                &[&id::cuid(), &user, &month],
            )
            .await?;
        }
    }
    Ok(())
}

/// Takes `amount` from `user`, if they have it.
async fn take(tx: &Tx, user: &str, amount: i64) -> Result<(), Error> {
    let taken = tx
        .all(
            "coins.take",
            r#"update user_profile set coins = coins - $2, "updatedAt" = $3 where "userId" = $1 and coins >= $2 returning 1"#,
            &[&user, &amount, &At::now()],
        )
        .await?;
    if taken.is_empty() {
        tx.doom();
        return Err(Error::Insufficient { required: amount });
    }
    Ok(())
}

/// Destroys `amount` coins of `user`: a purchase, a fee, a stake (`debitCoins` with `opts.tx`).
pub async fn debit(tx: &Tx, user: &str, amount: i64, opts: Move<'_>) -> Result<Moved, Error> {
    assert_amount(amount)?;
    if let Some(key) = opts.key
        && let Some(found) = earlier(tx, key).await?
    {
        return Ok(replayed(found));
    }
    let kind = opts.kind.unwrap_or(Kind::Purchase);
    if kind == Kind::Gift || opts.to_member {
        assert_no_recovery_hold(tx, user).await?;
    }
    if kind == Kind::Wager {
        assert_play_allowed(tx, user, amount).await?;
    }
    assert_spend_allowed(tx, user, amount, kind).await?;
    ensure_profile(tx, user).await?;
    take(tx, user, amount).await?;
    let entity = (opts.entity_type, opts.entity_id);
    Ok(applied(record(tx, Some(user), None, amount, kind, opts.note, entity, opts.key).await?))
}

/// Moves `amount` from one member to another, of which `fee` is destroyed (`transferCoins` with `opts.tx`).
pub async fn transfer(tx: &Tx, from: &str, to: &str, amount: i64, fee: i64, opts: Move<'_>) -> Result<Moved, Error> {
    assert_amount(amount)?;
    if from == to {
        return Err(Error::Invalid(amount));
    }
    if fee < 0 || fee >= amount {
        return Err(Error::Invalid(fee));
    }
    let delivered = amount - fee;
    if let Some(key) = opts.key
        && let Some(found) = earlier(tx, key).await?
    {
        return Ok(replayed(found));
    }
    let kind = opts.kind.unwrap_or(Kind::Tip);
    assert_no_recovery_hold(tx, from).await?;
    assert_spend_allowed(tx, from, amount, kind).await?;
    ensure_profile(tx, from).await?;
    ensure_profile(tx, to).await?;
    take(tx, from, amount).await?;
    tx.all(
        "coins.give",
        r#"update user_profile set coins = coins + $2, "updatedAt" = $3 where "userId" = $1"#,
        &[&to, &delivered, &At::now()],
    )
    .await?;
    let entity = (opts.entity_type, opts.entity_id);
    let id = record(tx, Some(from), Some(to), delivered, kind, opts.note, entity, opts.key).await?;
    if fee > 0 {
        record(tx, Some(from), None, fee, kind, Some("Transaction fee"), entity, None).await?;
    }
    Ok(applied(id))
}

/// A movement in a transaction of its own. Should another request with the same key get there between the look and the
/// write, its row is the answer (`execute`, when the ledger owns the transaction).
macro_rules! own {
    ($app:expr, $opts:expr, |$tx:ident| $moving:expr) => {{
        let $tx = $app.db.begin().await?;
        match $moving.await {
            Ok(moved) => {
                // Nothing moved, nothing stays: a replay, or a top-up for somebody who needs none.
                if moved.applied {
                    $tx.commit().await?;
                }
                Ok(moved)
            }
            Err(Error::Fail(fail)) if $opts.key.is_some() && fail.is_unique_violation() => {
                drop($tx);
                let row = $app
                    .db
                    .one("coins.byKey", r#"select id from coin_transaction where "idempotencyKey" = $1"#, &[&$opts.key])
                    .await?;
                let transaction = row.map(|row| row.try_get(0)).transpose().map_err(Fail::from)?;
                Ok(Moved { applied: false, replayed: true, transaction })
            }
            Err(error) => Err(error),
        }
    }};
}

/// `creditCoins` on its own.
pub async fn credit_now(app: &App, user: &str, amount: i64, opts: Move<'_>) -> Result<Moved, Error> {
    own!(app, opts, |tx| credit(&tx, user, amount, opts))
}

/// `debitCoins` on its own.
pub async fn debit_now(app: &App, user: &str, amount: i64, opts: Move<'_>) -> Result<Moved, Error> {
    own!(app, opts, |tx| debit(&tx, user, amount, opts))
}

/// `transferCoins` on its own.
pub async fn transfer_now(
    app: &App,
    from: &str,
    to: &str,
    amount: i64,
    fee: i64,
    opts: Move<'_>,
) -> Result<Moved, Error> {
    own!(app, opts, |tx| transfer(&tx, from, to, amount, fee, opts))
}

/// A top-up for whoever holds less than `below` (`onlyIfBalanceBelow`), checked in the update itself. Not eligible is
/// `applied: false`, and leaves nothing behind.
pub async fn top_up(app: &App, user: &str, amount: i64, below: i64, opts: Move<'_>) -> Result<Moved, Error> {
    assert_amount(amount)?;
    own!(app, opts, |tx| async {
        if let Some(key) = opts.key
            && let Some(found) = earlier(&tx, key).await?
        {
            return Ok(replayed(found));
        }
        ensure_profile(&tx, user).await?;
        let granted = tx
            .all(
                "coins.topUp",
                r#"update user_profile set coins = coins + $2, "updatedAt" = $4 where "userId" = $1 and coins < $3 returning 1"#,
                &[&user, &amount, &below, &At::now()],
            )
            .await?;
        if granted.is_empty() {
            return Ok(Moved { applied: false, replayed: false, transaction: None });
        }
        let kind = opts.kind.unwrap_or(Kind::Reward);
        let entity = (opts.entity_type, opts.entity_id);
        Ok::<_, Error>(applied(record(&tx, None, Some(user), amount, kind, opts.note, entity, opts.key).await?))
    })
}

/// `awardCoins`: a reward that never fails what it rewards. True when the member has it, now or from before.
pub async fn award(app: &App, user: &str, amount: i64, opts: Move<'_>) -> bool {
    if amount <= 0 {
        return false;
    }
    match credit_now(app, user, amount, opts).await {
        Ok(moved) => moved.applied || moved.replayed,
        Err(error) => {
            eprintln!("[api] coins: award failed: {error:?}");
            false
        }
    }
}

/// `getBalance`: 0 for a member with no profile.
pub async fn balance(app: &App, user: &str) -> Result<i64, Fail> {
    let row = app.db.one("coins.balance", r#"select coins from user_profile where "userId" = $1"#, &[&user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}
