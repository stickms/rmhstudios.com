//! `lib/gifting/birthday.server.ts` (`notifyTodaysBirthdays`), `lib/gifting/exchange.server.ts` (`sweepDueExchanges`,
//! `runDraw`) with `lib/gifting/secret-santa.ts`, and `lib/communities/challenge.server.ts`
//! (`finalizeDueChallenges`).

use std::collections::{HashMap, HashSet};

use site_api::fail::Fail;
use site_api::id;
use site_api::js::{At, Json};
use site_api::notify::{self, Notice, Preview, Type};

use crate::Ctx;

pub async fn birthdays(ctx: &Ctx) -> Result<(), Fail> {
    let (year, month, day) = ctx.now.date();
    let (year, month, day) = (year as i32, month as i32, day as i32);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    // Feb 29 is observed on Feb 28 where there is none.
    let days: Vec<i32> = if month == 2 && day == 28 && !leap { vec![28, 29] } else { vec![day] };
    let due = ctx
        .db
        .all(
            "jobs.birthdays.due",
            r#"select "userId" from user_birthday where month = $1 and day = any($2)
               and ("lastNotifiedYear" is null or "lastNotifiedYear" < $3) limit 500"#,
            &[&month, &days, &year],
        )
        .await?;
    for row in &due {
        let user: String = row.try_get(0)?;
        let app = ctx.app().await?;
        // The claim: of two runs at once one tells the followers.
        let claim = ctx
            .db
            .all(
                "jobs.birthdays.claim",
                r#"update user_birthday set "lastNotifiedYear" = $2, "updatedAt" = $3
                   where "userId" = $1 and ("lastNotifiedYear" is null or "lastNotifiedYear" < $2) returning 1"#,
                &[&user, &year, &At::now()],
            )
            .await?;
        if claim.is_empty() {
            continue;
        }
        let Some(row) =
            ctx.db.one("jobs.birthdays.who", r#"select name, handle from "user" where id = $1"#, &[&user]).await?
        else {
            continue;
        };
        let name: Option<String> = row.try_get(0)?;
        let handle: Option<String> = row.try_get(1)?;
        let who = name.unwrap_or_else(|| match handle.as_deref().filter(|handle| !handle.is_empty()) {
            Some(handle) => format!("@{handle}"),
            None => "Someone you follow".to_owned(),
        });
        let link = format!("/u/{}", handle.as_deref().unwrap_or(&user));
        let followers = ctx
            .db
            .all(
                "jobs.birthdays.followers",
                r#"select "followerId" from follow where "followingId" = $1 order by "createdAt" desc limit 1000"#,
                &[&user],
            )
            .await?;
        for row in &followers {
            let follower: String = row.try_get(0)?;
            notify::create(
                app,
                &Notice {
                    actor: Some(&user),
                    entity: Some(("birthday", &user)),
                    preview: Preview::key("birthday-today", vec![("name", who.as_str().into())]),
                    link: Some(&link),
                    ..Notice::new(&follower, Type::System)
                },
            )
            .await;
        }
    }
    Ok(())
}

const EXCHANGE_MIN_MEMBERS: usize = 3;

pub async fn exchange_draws(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.exchange.due",
            r#"select id from gift_exchange where status = 'OPEN' and "drawAt" <= $1 order by "drawAt" limit 20"#,
            &[&ctx.now],
        )
        .await?;
    for row in &due {
        let id: String = row.try_get(0)?;
        if let Err(error) = draw(ctx, &id).await {
            eprintln!("[jobs] exchange-draws: {id}: {error:?}");
        }
    }
    Ok(())
}

async fn draw(ctx: &Ctx, exchange: &str) -> Result<(), Fail> {
    let app = ctx.app().await?;
    let sql = r#"select kind, status, title, "organizerId" from gift_exchange where id = $1"#;
    let Some(row) = ctx.db.one("jobs.exchange.one", sql, &[&exchange]).await? else { return Ok(()) };
    let kind: String = row.try_get(0)?;
    if row.try_get::<_, String>(1)? != "OPEN" {
        return Ok(());
    }
    let title: String = row.try_get(2)?;
    let organizer: String = row.try_get(3)?;
    let members = ctx
        .db
        .all(
            "jobs.exchange.members",
            r#"select "userId", "excludeIds", tracks from gift_exchange_member where "exchangeId" = $1 limit 100"#,
            &[&exchange],
        )
        .await?;
    let mut ids = Vec::new();
    let mut excluded: Vec<(String, Vec<String>)> = Vec::new();
    for row in &members {
        let user: String = row.try_get(0)?;
        let others: Option<Vec<String>> = row.try_get(1)?;
        let tracks: Option<Json> = row.try_get(2)?;
        // A mixtape draws only those who put something on theirs.
        if kind == "MIXTAPE" && tracks.as_ref().and_then(Json::as_array).is_none_or(<[Json]>::is_empty) {
            continue;
        }
        excluded.push((user.clone(), others.unwrap_or_default()));
        ids.push(user);
    }
    ids.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let in_draw: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut banned: HashSet<(&str, &str)> = HashSet::new();
    for (user, others) in &excluded {
        for other in others.iter().filter(|other| in_draw.contains(other.as_str())) {
            banned.insert((user, other));
            banned.insert((other, user));
        }
    }

    // `randomInt(1, 2 ** 31 - 1)`: from a random UUID's first 32 bits.
    let random = u32::from_str_radix(&id::uuid_v4()[..8], 16).map_err(Fail::broke)?;
    let seed = 1 + (random % (i32::MAX as u32 - 1)) as i32;
    let drawn = (ids.len() >= EXCHANGE_MIN_MEMBERS).then(|| assign(&ids, &banned, seed as u32)).flatten();
    let link = format!("/exchange/{exchange}");
    let at = At::now();

    let Some((pairs, single_cycle)) = drawn else {
        let claim = ctx
            .db
            .all(
                "jobs.exchange.failed",
                r#"update gift_exchange set status = 'FAILED', "drawnAt" = $2 where id = $1 and status = 'OPEN'
                   returning 1"#,
                &[&exchange, &at],
            )
            .await?;
        if !claim.is_empty() {
            let params =
                vec![("title", title.as_str().into()), ("min", notify::Param::Number(EXCHANGE_MIN_MEMBERS as f64))];
            notify::create(
                app,
                &Notice {
                    entity: Some(("exchange", exchange)),
                    preview: Preview::key("exchange-undrawable", params),
                    link: Some(&link),
                    ..Notice::new(&organizer, Type::System)
                },
            )
            .await;
        }
        return Ok(());
    };

    let tx = ctx.db.begin().await?;
    let claim = tx
        .all(
            "jobs.exchange.claim",
            r#"update gift_exchange set status = 'DRAWN', seed = $2, "singleCycle" = $3, "drawnAt" = $4
               where id = $1 and status = 'OPEN' returning 1"#,
            &[&exchange, &seed, &single_cycle, &at],
        )
        .await?;
    if claim.is_empty() {
        return Ok(());
    }
    for (giver, recipient) in &pairs {
        tx.all(
            "jobs.exchange.pair",
            r#"update gift_exchange_member set "recipientId" = $3 where "exchangeId" = $1 and "userId" = $2"#,
            &[&exchange, giver, recipient],
        )
        .await?;
    }
    tx.commit().await?;

    let words = if kind == "MIXTAPE" { "exchange-drawn-mixtape" } else { "exchange-drawn" };
    for user in &ids {
        notify::create(
            app,
            &Notice {
                entity: Some(("exchange", exchange)),
                preview: Preview::key(words, vec![("title", title.as_str().into())]),
                link: Some(&link),
                ..Notice::new(user, Type::System)
            },
        )
        .await;
    }
    Ok(())
}

const STEP_BUDGET: u32 = 200_000;

/// `mulberry32`.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    fn shuffled<'a>(&mut self, of: &'a [String]) -> Vec<&'a str> {
        let mut out: Vec<&str> = of.iter().map(String::as_str).collect();
        for at in (1..out.len()).rev() {
            let other = (self.next() * (at + 1) as f64) as usize;
            out.swap(at, other);
        }
        out
    }
}

struct Search<'a> {
    order: Vec<&'a str>,
    recipients: Vec<&'a str>,
    banned: &'a HashSet<(&'a str, &'a str)>,
    used: HashSet<&'a str>,
    path: Vec<&'a str>,
    steps: u32,
}

impl<'a> Search<'a> {
    fn allowed(&self, giver: &str, recipient: &str) -> bool {
        giver != recipient && !self.banned.contains(&(giver, recipient))
    }

    fn over(&mut self) -> bool {
        self.steps += 1;
        self.steps > STEP_BUDGET
    }

    /// One cycle through everybody.
    fn cycle(&mut self) -> bool {
        if self.over() {
            return false;
        }
        let Some(&last) = self.path.last() else { return false };
        if self.path.len() == self.order.len() {
            return self.allowed(last, self.path[0]);
        }
        for at in 0..self.order.len() {
            let next = self.order[at];
            if self.used.contains(next) || !self.allowed(last, next) {
                continue;
            }
            self.path.push(next);
            self.used.insert(next);
            if self.cycle() {
                return true;
            }
            self.path.pop();
            self.used.remove(next);
        }
        false
    }

    /// Anybody for each but themselves: `path[i]` receives from `order[i]`.
    fn any(&mut self, giver: usize) -> bool {
        if self.over() {
            return false;
        }
        if giver == self.order.len() {
            return true;
        }
        for at in 0..self.recipients.len() {
            let recipient = self.recipients[at];
            if self.used.contains(recipient) || !self.allowed(self.order[giver], recipient) {
                continue;
            }
            self.path.push(recipient);
            self.used.insert(recipient);
            if self.any(giver + 1) {
                return true;
            }
            self.used.remove(recipient);
            self.path.pop();
        }
        false
    }
}

/// `drawExchange`: the pairs and whether they are one cycle, the same for the same seed as the TypeScript draws, which
/// audits a draw by running it again.
fn assign<'a>(
    members: &'a [String],
    banned: &'a HashSet<(&'a str, &'a str)>,
    seed: u32,
) -> Option<(HashMap<&'a str, &'a str>, bool)> {
    if members.iter().collect::<HashSet<_>>().len() != members.len() {
        return None;
    }
    let mut rng = Rng(seed);
    let order = rng.shuffled(members);
    let first = *order.first()?;
    let mut search =
        Search { order, recipients: Vec::new(), banned, used: HashSet::from([first]), path: vec![first], steps: 0 };
    if search.cycle() {
        let path = &search.path;
        let pairs = path.iter().enumerate().map(|(at, giver)| (*giver, path[(at + 1) % path.len()])).collect();
        return Some((pairs, true));
    }
    search.recipients = rng.shuffled(members);
    search.used.clear();
    search.path.clear();
    search.steps = 0;
    search.any(0).then(|| (search.order.iter().copied().zip(search.path.iter().copied()).collect(), false))
}

pub async fn challenges(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.challenge.due",
            r#"select id from community_challenge where "finalizedAt" is null and "voteEndsAt" <= $1
               order by "voteEndsAt" limit 50"#,
            &[&ctx.now],
        )
        .await?;
    for row in &due {
        let id: String = row.try_get(0)?;
        if let Err(error) = finalize(ctx, &id).await {
            eprintln!("[jobs] challenge finalize: {id}: {error:?}");
        }
    }
    Ok(())
}

async fn finalize(ctx: &Ctx, challenge: &str) -> Result<(), Fail> {
    let app = ctx.app().await?;
    let claim = ctx
        .db
        .all(
            "jobs.challenge.claim",
            r#"update community_challenge set "finalizedAt" = $2
               where id = $1 and "finalizedAt" is null and "voteEndsAt" <= $2 returning 1"#,
            &[&challenge, &ctx.now],
        )
        .await?;
    if claim.is_empty() {
        return Ok(());
    }
    let sql = r#"select c.title, c."communityId", m.slug from community_challenge c
                 join community m on m.id = c."communityId" where c.id = $1"#;
    let Some(row) = ctx.db.one("jobs.challenge.one", sql, &[&challenge]).await? else { return Ok(()) };
    let (title, community, slug): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let entries = ctx
        .db
        .all(
            "jobs.challenge.entries",
            r#"select id, "postId", "userId", "voteCount", "createdAt" from community_challenge_entry
               where "challengeId" = $1 order by "voteCount" desc, "createdAt" limit 500"#,
            &[&challenge],
        )
        .await?;
    // `pickWinner`: the most votes, then the earliest, then the lowest id; nobody without a vote.
    let mut best: Option<(i32, i64, String, String, String)> = None;
    for row in &entries {
        let votes: i32 = row.try_get(3)?;
        let at = row.try_get::<_, At>(4)?.0;
        let id: String = row.try_get(0)?;
        let better = best.as_ref().is_none_or(|(most, when, known, _, _)| {
            votes > *most
                || (votes == *most && (at < *when || (at == *when && id.encode_utf16().lt(known.encode_utf16()))))
        });
        if votes > 0 && better {
            best = Some((votes, at, id, row.try_get(1)?, row.try_get(2)?));
        }
    }
    let Some((_, _, winner, post, user)) = best else { return Ok(()) };
    ctx.db
        .all(
            "jobs.challenge.winner",
            r#"update community_challenge set "winnerEntryId" = $2 where id = $1"#,
            &[&challenge, &winner],
        )
        .await?;

    let find = r#"select id from community_flair where "communityId" = $1 and name = 'Challenge winner'"#;
    let mut flair = ctx.db.one("jobs.challenge.flair", find, &[&community]).await?;
    if flair.is_none() {
        // Position 20 (`FLAIR_MAX_PER_COMMUNITY`): after a moderator's own.
        ctx.db
            .all(
                "jobs.challenge.newFlair",
                r#"insert into community_flair (id, "communityId", name, color, position)
                   values ($1, $2, 'Challenge winner', 'warning', 20) on conflict ("communityId", name) do nothing"#,
                &[&id::cuid(), &community],
            )
            .await?;
        app.cache.drop_key(&format!("community:flairs:{community}")).await;
        flair = ctx.db.one("jobs.challenge.flair", find, &[&community]).await?;
    }
    if let Some(flair) = flair {
        let flair: String = flair.try_get(0)?;
        ctx.db
            .all(
                "jobs.challenge.postFlair",
                r#"insert into community_post_flair ("postId", "flairId") values ($1, $2)
                   on conflict ("postId") do update set "flairId" = excluded."flairId""#,
                &[&post, &flair],
            )
            .await?;
    }
    let link = format!("/c/{slug}");
    notify::create(
        app,
        &Notice {
            entity: Some(("rmhark", &post)),
            preview: Preview::key("community-challenge-won", vec![("title", title.as_str().into())]),
            link: Some(&link),
            ..Notice::new(&user, Type::System)
        },
    )
    .await;
    Ok(())
}
