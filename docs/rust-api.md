# Moving an endpoint to Rust

How an endpoint of the site's API goes from Node to `web-rs/crates/api`, by several machines at once. For pages there is
[its own guide](rust-port.md); how the web server works is in [the Rust web server](web-rs.md).

**The rule above all others: an endpoint that checks less than Node's does is a failure of the whole.** One that answers
differently is a bug. When you cannot make one exactly as strict, leave it with Node and say why.

## How a request is answered

`rmh-web` looks at every request under `/api/` first. If the endpoint is in `site_endpoints::all`
(`crates/endpoints/registry/src/lib.rs`), Rust answers. Everything else goes to Node, unchanged, and Node keeps every
endpoint until the last has moved: it is what Rust is compared with, and the way back.

- A page Rust draws asks through the same door. `asks`, `member_asks` and `/api/viewer` are answered in the process,
  with no HTTP, by the same code with the same checks. Only the rate limit does not count them, as it does not count
  what Node's pages read.
- `paths.txt` holds the paths of **all** endpoints, Node's too, so `/api/things/new` is never taken for
  `/api/things/$id`. `pnpm api:routes` writes it. A path spelled in a way Node would tidy first (another case, `//`,
  `..`, a slash or a space at the end, `%41` for a letter) goes to Node.
- **A wanted difference:** a letter outside ASCII that a client puts into an address as it is, not as `%C3%A9`, is read
  as UTF-8. Node reads each of its bytes as a letter of its own. No browser sends one.
- A write runs to its end even if the reader leaves. A panic is a 500 for that request alone.

**Turning it off.** `WEB_RS_API=0` in the environment gives the whole API back to Node. `WEB_RS_API_OFF` gives back
single endpoints, with commas between them: `/api/viewer,POST /api/things/$id`. Neither needs a new build. `0`, `false`,
`off` and `no` are the same, in any case. A name in the list that nothing has leaves **all** of it to Node: whoever
turns one off in a hurry and misspells it is safe, and the log says why.

Rust also leaves all of it to Node, and says so at start, when it could not be as strict: a database or Redis that asks
for TLS (`PGSSLMODE` too), an address it cannot read or that Node might read otherwise (a host behind the question mark,
a second `@`), `BETTER_AUTH_SECRETS`, or no secret. Until both databases have answered a first question, Node answers
everything. `deploy/smoke-test.sh` asks for `/api/news/stories` and fails a release whose Rust does not answer it,
unless a switch says so.

**While the old and the new server run at once**, as in every deploy, nothing has to agree but what is outside of both:
the tables, the sessions, and in Redis the counts of the rate limits, the caches and `cache:invalidate`. Rust writes all
of these as Node does. So a request may go to either, and a rollback leaves nothing behind.

A connection pooler is known by its port, 6432 or 5433. One on another port needs `DATABASE_PREPARE=0`, for Node and for
Rust: two processes may otherwise take each other's prepared statements. Should the database say that a statement is
lost or there twice, Rust prepares none from then on.

## Move one

1. **Read Node's.** The module (`lib/**/api/*.server.ts`), its contract, its schema, and every function it calls down to
   the database. `bash scripts/web-rs/machine.sh sql GET '/api/things?x=1' '<cookie>'` prints the SQL Node really runs,
   with its parameters. Take that and not what you think the query builder does. With several trees on one machine it
   prints the queries of all.
2. **Write it** in `crates/endpoints/<area>/src/<domain>.rs` ([the areas](web-rs.md#the-crates-of-pages-and-endpoints)).
   Look first whether what it calls is there already (`rg 'fn ' crates/api/src`). `endpoints/settings.rs` has reads and writes, `news.rs` a query, a filter and a cache,
   `viewer.rs` several things at once with a limit on their time.
3. **Name it** in `crates/endpoints/registry/src/lib.rs`, a line for each file, and in its area's `lib.rs`. One that is registered through a helper of its own (`v1`,
   `exchange`) is only seen by the checks if `scripts/web-rs/api-endpoints.mjs` names the helper.
4. **Write its cases** in `testing/integration/rust-api/<domain>.ts`.
5. `bash scripts/web-rs/machine.sh api things` builds, serves and compares. A test fails for an endpoint without cases.
   What is written and has no cases yet is named in `UNPROVEN` in the registry, and stays Node's.
   `pnpm test scripts/web-rs/__tests__/rust-api.test.ts` finds one without cases, or cases without one, with no server.
6. `machine.sh check`, `pnpm check:consistency` on the staged files, commit, push.

Leave Node's module where it is. A later change to either is a change to both.

### The options

| `defineHandler`, `implement`            | Rust                                                                    |
| --------------------------------------- | ----------------------------------------------------------------------- |
| `auth: 'required'` or none              | nothing: members only is what an endpoint is                            |
| `auth: 'admin'`, `'optional'`, `'none'` | `.for_whom(Who::Admin)`, `Who::Anybody`, `Who::Unasked`                 |
| `rateLimit: 'read'`                     | `.limit(READ)`                                                          |
| `{ limit, windowMs, prefix, message }`  | `.limit(Limit::new(prefix, limit, window_ms).saying(message))`          |
| `applyMultiplier: false`                | `.exact()` on the limit. **Without it the limit is four times as wide** |
| `{ policy: 'write', scope: 'user' }`    | `.limit(WRITE.by_member())`. With no `policy` and no `prefix`: `write`  |
| `rateLimitExemptAdmin`, `allowBanned`   | `.admins_unlimited()`, `.banned_too()`                                  |
| `feature: 'bulk-content'`               | `.feature(entitle::BULK_CONTENT)`                                       |
| `body`, `query`                         | the endpoint's second argument, a type with `Input`                     |
| `maxBodyBytes`, `allowEmptyBody`        | `.most_body(n)`, `.empty_body()`                                        |
| `verboseValidationErrors`, `invalid`    | `Invalid::Saying(reply)` out of `Input::read`                           |
| `idempotent`                            | `.idempotent()`                                                         |
| `cache: CACHE_POLICY.liveList`, `etag`  | `.cached(LIVE_LIST)`, `.etag(true)`                                     |
| `microCache: false`                     | `.not_micro()`. **Easy to miss**: without it a change shows late        |

`trustedOrigins`, `alternateAuth` and `withDeveloperApi` have no counterpart yet. An endpoint with one of them stays
until somebody writes it, in a commit of its own.

The checks and their order are in `endpoint::answer` and nowhere else. An endpoint cannot skip one, so do not write any
of them by hand. What a handler checks **itself** is yours to carry over, line by line: whose row it is, who may see it,
who is blocked, what a community allows, `withRateLimit` or `checkRateLimit` inside the handler
(`ctx.limiter.check(&limit, who)`; `withRateLimit` of `lib/rate-limit.ts` counts in the process alone, which is
`check_here`), `isAdmin` (`ctx.is_admin()`).

### What it says

- `Json(value)` is `Response.json(value)`. `Reply::json(&value)?.header(…)` has a status or headers of its own.
- `return Err(Reply::error(404, "Not found").into())` is Node's `return Response.json({ error }, { status })`.
  `Fail::thrown(status, code, text)` is `throw new AppError(code)`. They differ under `Idempotency-Key`.
- `?` on a query is Node's exception: a 500 that says nothing, and a line in the log. Where Node catches it and answers
  something, so must you. A 500 that the handler answers itself is `Ok(Reply::error(500, …))` and not `?`: an answer has
  `Vary: Cookie`, an exception has not.

### One case that stays Node's

`Err(Fail::Node)` in a `GET` sends that one request on to Node, as if Rust had no such endpoint. It is for a rare case
that would hold up the whole endpoint: the feed of a member whose scheduled post is due, which Node publishes as it
answers, a cursor that neither server wrote, a date only JavaScript reads. Say it before anything is counted or written.
A write cannot: its body has been read. The addresses go into the case's `nodes`.

### The same bytes

The body is compared byte for byte.

- Fields come in the order Node writes them, which is the order of the object literal, or of `select` for a row passed
  through. A field that is `undefined` in JavaScript is not there (`skip_serializing_if`); one that is `null` is.
- Times are `js::At`, `BIGINT` is `js::Big`, a `jsonb` column is `js::Json`, `DECIMAL` is text (`::text` in the query).
- A division, an average or a score is an `f64`, written as JavaScript writes it. `Math.round` rounds a half up:
  `(x + 0.5).floor()`.
- `text.length` counts UTF-16 units: `js::len`, `js::head`. **Zod counts characters** in `.min`, `.max` and `.length`:
  `js::points`, which `valid::text` and `trimmed` use. So a `.slice(0, 500)` behind a `.max(500)` does cut:
  `js::stored`. `\s` and `trim()` are `js::is_space`, `js::trim`. `Number(text)` is `js::number`. `new Date(text)` is
  `At::parse`.
- `localeCompare` sorts as ICU does. Let the database sort: `order by title collate "en-x-icu"`.
- What the code takes from a TypeScript catalogue (shop items, games, badges) comes with the build: a field of `api` in
  `scripts/web-rs/bridge.ts` and of `Build` in `crates/api/src/lib.rs`. Do not copy a catalogue into Rust. A short list
  that is copied gets a line in `scripts/web-rs/__tests__/rust-api.test.ts`.

A body is read by `js::Json::parse`, as `JSON.parse` does: half an emoji becomes U+FFFD, which is what Node's driver
writes, and a number that is too large is infinity, so check a number's range. More than 128 lists in one another are
refused.

### The database

- `ctx.db.one("thing.byId", sql, &[&id])` and `.all(…)`. The name is for the metrics. `ctx.read` where Node says
  `dbRead`. A statement that varies is a `db::Sql`: a value goes in through `arg`, **never into the text**.
- Cast an enum: `status::text` in what you select, `$1::text::"Status"` in what you give.
- The query builder does things that a table does not say. An insert needs its id (`id::cuid()`) and every column with
  `$defaultFn`. An insert **and** an update set `updatedAt` where the schema has `$onUpdate`. `findMany` with `include`
  is several queries; one with a join is fine if the rows and their order are the same.
- Its order is not only what `orderBy` says. A `findMany` with `take`, `skip` or `cursor` also sorts by the primary key,
  ascending, after `orderBy`. A relation inside `include` with `take` does so only when it has no `orderBy`, and
  `findFirst` never. A `cursor` is the place of its row, which need be neither the reader's nor in the list, and
  `skip: 1` then drops the first row, whichever it is. A list column that is null is `[]`:
  `coalesce("imageUrls", '{}')`.
- Several writes that belong together: `let tx = ctx.db.begin().await?; … tx.commit().await?`. Without `commit` it is
  rolled back. Take the locks Node takes, in its order.
- **Every read with a `limit` ends its order with the primary key**, ascending, as Node's does. The comparison empties
  the cache between the servers, so it sees a missing one if the seed has rows that are otherwise equal.
- **Never a time limit on a query itself.** A query dropped halfway still runs. `crate::in_time(patience, work)` gives
  the work a task of its own, which ends by itself and leaves its answer in the cache.
- A column `with time zone` (the exchange's, `signal_forge_player."updatedAt"`) is given a `db::Moment(at)`, and every
  other an `At`.
- An `upsert` of only the fields that were said is `db::Upsert`.
- A row that Node changes or deletes with `update` or `delete` must be there: `tx.must(…)` with `returning`. With
  `tx.all` two presses at once both take one off a count. The comparison sends every write twice at once and looks at
  the rows.
- Independent reads go at once: `tokio::try_join!`. Never one query for each row.

### The cache

`ctx.cache.get(key, Keep::ms(60_000), load)` is `cached()`, `.maybe` is `cachedNullable`, `.many` is `cachedMany`,
`.aging` is `cachedSWR`. `Keep::ms(…).here()` is `l2: false`, `.tagged(&["x"])` is `tags`.

**Both servers use one cache.** Use Node's key, and make the value's JSON what Node stores, all of it, or give yours a
key of its own and drop both wherever Node drops the first. What a write drops in Node it drops here: `drop_key`,
`drop_prefix`, `drop_tag` reach both.

A kept answer that says who may see what is checked again each time it is served, as `reconcileCachedPage` does for the
feed: `.aging_or_new` says whether this very request made the value. A value from Redis was perhaps written by the other
server: read it into a type that refuses what is not whole, and it is made anew.

### Its cases

One case for each endpoint (`testing/integration/rust-api/cases.ts` explains the fields). `paths` holds the plain
address, every filter and page, one that finds nothing, a thing that is not the reader's, and every way to be wrong.
`bodies` the same for a write, `before` puts the rows back, `rows` lists **every** table it writes: also the ledger, the
notification, the counter. `seed` makes rows that tell answers apart: two at one moment, a deleted one, a private one, a
blocked author, quotes and emoji in a text.

You need not write what every endpoint gets by itself: five readers (nobody, a member, somebody else, an admin, a banned
one), cookies that are forged, swapped, over or ended, requests from other sites, bodies that are no JSON or too long,
`If-None-Match`, `HEAD`, a used-up limit counted across both servers, and values read out of the other server's cache.

For an endpoint that brings a kept answer up to date, set `fresh`, and let `meanwhile` change the rows behind the
servers' backs: delete, make private, block, unfollow. Both must then say the same of what they had kept. `headers` asks
each path again with a header of its own, such as a token. One endpoint may have several cases.
`insert(db, table, rows)` (`insert.ts`) writes rows as JSON has them, enums and lists too.

An `unstable` field is not compared. Name one only with the reason beside it. `anyOrder` names lists that Node reads in
no order. `softLimit` is for an endpoint that answers a 200 with nothing past its limit. `rows.ts` puts rows and people
in.

A case that ties two rows where Node's query leaves the order open passes today and fails tomorrow: Postgres changes its
plan for a statement after five runs. Give such rows different moments, or say `anyOrder`.

## What is there

| File (`crates/api/src/`)       | What it is                                                                                   |
| ------------------------------ | -------------------------------------------------------------------------------------------- |
| `endpoint.rs`                  | `Endpoint`, its options, `Ctx`, `Input`, and `answer`: every check in its order              |
| `session.rs`                   | Better Auth's cookies and session: signature, the copy in the cookie, expiry, extension      |
| `entitle.rs`, `limit.rs`       | Plans and what they open. Rate limits, counted in Redis under Node's keys                    |
| `client_ip.rs`, `paths.rs`     | Whose request it is. Which endpoint a path is                                                |
| `db.rs`, `redis.rs`            | Postgres and Redis under the limits of `lib/db.server.ts` and `lib/redis.server.ts`          |
| `cache.rs`, `idempotency.rs`   | `cached()` and its channel. `Idempotency-Key`                                                |
| `valid.rs`, `js.rs`            | Reading a body and a query as Zod does. JSON, dates, numbers and text as JavaScript has them |
| `catalog.rs`, `ranking.rs`     | The shop, the themes and the titles as the build knows them. The order of creations          |
| `reply.rs`, `fail.rs`, `id.rs` | Answers, refusals, ids                                                                       |
| `posts.rs`, `people.rs`        | How a post, a poll, a quote and a member are shown                                           |
| `visible.rs`, `cursor.rs`      | Who may read a post, whom a viewer has hidden. Where a page of a list ends                   |
| `fuzzy.rs`                     | Finding a thing by roughly its name, with the scores of `lib/search/score.ts`                |
| `chats.rs`                     | Who may read a conversation, and what is said of it in a list                                |
| `restrictions.rs`              | A member's timeouts: what every write that one can gate asks first                           |
| `metrics.rs`                   | What the admin performance page shows, as the process `web-rs`                               |

Not there yet: jobs for the queue, the developer API's wrapper. Whoever needs one first writes it as strict as Node's,
in a commit of its own, and tells the others.

### A stream

`stream::open(&ctx, lifetime, |events| async move { … })` is a `Reply` that goes on: Server-Sent Events, or words as a
model says them. Write an ordinary loop. When the reader leaves, the lifetime ends, their session runs out or the server
stops, the loop is dropped at whatever it awaits, with all that it listened to: there is no teardown to write. So do not
do work in it that must be finished; `stream::open_to_the_end` is for that, and there sending says whether anybody still
reads.

- `events.event(name, data)`, `.json(name, &value)`, `.data(&value)`, `.comment("ping")`, `.raw(text)`. A reader who
  falls 512 pieces behind is cut off.
- `ctx.bus.publish(namespace, key, &value).await` and `.subscribe(namespace, key).await` are `createBus`: the channel
  `rt:{namespace}:{key}`, heard by Node too. **A write that Node's endpoint announces, Rust announces**, or its open
  pages do not move. Subscribe before reading what the stream starts from, and before asking who may hear it.
- The reply has the usual headers of a stream; `.header(…)` puts others in their place.
- Its path ends in `/stream`, or it gets its own place in the check for cases: the comparison of the others cannot wait
  for it to end. `testing/integration/rust-api-streams.test.ts` opens both and publishes to both.
- Rate limits are the endpoint's own `checkRateLimit`, so `ctx.limiter.check` inside it (`endpoints/streams.rs`).

### A file

**Who may read, replace or delete a file is the endpoint's to check**, as Node's handler does: the store asks nothing. A
name from outside is a key only after `storage::keys::is_safe_filename`; `keys::owns_feed_image` says whether a member's
address is theirs.

- **Taking one.** The endpoint's input is `multipart::Form`; give it `.most_body(n)` with Node's `maxBodyBytes`.
  `form.file("avatar")`, `form.files("images")`, `form.text("alt")`. `Form(None)` is a body that is no form, where
  `formData()` throws: say what Node says then. `sniff::image_type`, `image_ext`, `is_audio_file`, `audio_container` say
  what a file is; never its name or `content_type`.
- **A picture**: `media::prepare(&ctx, data, media::POST, tier)`, your check of `prepared.bytes()` where Node has
  `reserve`, then `prepared.store(&ctx, owner, entity)`. `media::record` makes the `Media` row (only for a caller that
  attaches it later), `media::attach` ties rows to a post inside your transaction. `picture::optimize` alone resizes,
  and `video::compress` runs ffmpeg.
- **The store**: `ctx.storage.put(key, bytes, type)`, `.get`, `.open(key, range)`, `.size`, `.delete`, `.list`,
  `.put_verified`. It is R2 where `S3_*` is set, else the folder, under Node's keys (`storage::keys`).
- **Sending one**: `ctx.storage.open(key, range)` gives the body and its length; `stream::file(head, body)` is the
  reply.
- The purge of a CDN after a delete is `storage::purge`.

### A URL somebody gave

`safe_fetch::fetch(url, Options { … }).await` is `safeFetch`, and the only way: https unless `allow_http`, only public
addresses, the connection to the address that was checked, every redirect checked again, `timeout` over the whole hop.
`.bytes(most)` is `readBytesCapped` (None when longer, never cut). `safe_fetch::check_public_https` is
`assertPublicHttpsUrl`. A place the site names itself is asked with `outbound::send`. Tests fake what is asked; nothing
is sent to a real service.

Already there for what is asked of others: `unfurl` (a page's metadata, its icon, `canonicalize_url`, `read_capped` for
a body cut at a number of bytes, and the unfurler), `steam` (every form of an id, the Web API, custom names) and
`discord` (an Activity's token within its budget, who is in an instance, the code exchange).

## How an endpoint pays, notifies and counts

The same rows and the same words as the TypeScript, so an endpoint that does one of these need not stay Node's for it.
Do not write a second one: what is missing belongs in these files.

| TypeScript                                             | Rust (`site_api`, `crates/api/src/`)                       |
| ------------------------------------------------------ | ---------------------------------------------------------- |
| `awardCoins`                                           | `coins::award`                                             |
| `creditCoins`, `debitCoins`, `transferCoins` with `tx` | `coins::credit`, `debit`, `transfer`                       |
| the same without `tx`, `onlyIfBalanceBelow`            | `coins::credit_now`, `debit_now`, `transfer_now`, `top_up` |
| `createNotification`, `removeNotification`, `dispatch` | `notify::create`, `remove`, `dispatch`                     |
| `adjustNotifUnread`, `invalidateNotificationPrefs`     | `notify::adjust_unread`, `forget_preferences`              |
| `sendEmail`, `sendEmailBatch`, `sendOnce`              | `mail::send`, `send_batch`, `send_once`                    |
| `emitWebhookEvent`, `deliverToEndpoint`                | `webhooks::emit`, `deliver_to`                             |
| `feedEventBus.publish`, the other buses                | `ctx.bus.publish("feed", &format!("user:{id}"), &event)`   |

### Coins

```rust
let tx = ctx.db.begin().await?;
match coins::debit(&tx, &me.id, price, Move::new(Kind::Purchase).note("A hat").about("shop", &item)).await {
    Ok(paid) if !paid.replayed => { /* the rest of the purchase, in `tx` */ }
    Ok(_) => {}
    Err(coins::Error::Insufficient { .. }) => return Err(Reply::error(400, "Not enough coins").into()),
    Err(error) => return Err(error.into()),
}
tx.commit().await?;
```

The guards are inside: the recovery hold, the member's stake limits and monthly budget, and the refusals Node throws for
them. A balance never goes below zero, and a key pays once. **After an error the transaction cannot be committed.** A
key that another request took while yours ran is such an error inside your own transaction, as in Node;
`is_unique_violation` tells it.

### Counting what a member did

XP, quests, achievements, streaks and scores. Like notifications they are called **after `commit`** and never fail what
set them off.

| TypeScript                                              | Rust                                                                   |
| ------------------------------------------------------- | ---------------------------------------------------------------------- |
| `awardXp`, `claimSocialXp`                              | `progress::award_xp`, `claim_social_xp`                                |
| `progressQuests`, `recordGamePlay`, `recordStudyReview` | `progress::progress_quests`, `record_game_play`, `record_study_review` |
| `claimQuest`, `claimArcadeChallenge`                    | `progress::claim_quest`, `claim_challenge`                             |
| `grantAchievement`, `progressAchievement`               | `progress::grant_achievement`, `progress_achievement`                  |
| `checkIn`, `buyFreeze`, `reportGameResult`              | `progress::check_in`, `buy_freeze`, `report_game_result`               |
| `submitGameScore`                                       | `scores::submit`                                                       |

```rust
// A like, after its row is committed.
if progress::claim_social_xp(&ctx, &me.id, Some(("like", &post_id))).await {
    progress::award_xp(&ctx.app, &me.id, 5).await;
}
progress::progress_quests(&ctx, &me.id, "like_given", 1).await;

// A game's result: the endpoint checks the session and the body, `submit` does the rest.
let run = Submission { game: "nightrail", user: &me.id, score, progress, duration_ms, ..Submission::default() };
match scores::submit(&ctx.app, &run).await {
    Ok(done) => { /* done.ranked, done.moment */ }
    Err(scores::Error::Rejected(no)) => return Err(Reply::error(no.status, &no.error).into()),
    Err(scores::Error::Fail(fail)) => return Err(fail),
}
```

### Notifications

Call them **after `commit`**: they never fail what they tell of, and take the `App`.

```rust
notify::create(&ctx.app, &Notice {
    actor: Some(&me.id),
    entity: Some(("rmhark", &post_id)),
    preview: Preview::Text(&text),
    link: Some(&link),
    dedupe_unread: true,
    ..Notice::new(&author, Type::Like)
})
.await;
// A notice of the site's own, said in the reader's language: `notice('gift-coins', { amount })`.
let preview = Preview::key("gift-coins", vec![("amount", amount.into())]);
```

Blocks, muted conversations, the settings grid, quiet hours, deduplication and the unread counter are inside, and so is
web push (`push.rs`). Where TypeScript writes `db.notification.create` itself inside a transaction, write that insert
yourself in yours.

`testing/integration/rust-effects.test.ts` compares all of this with the TypeScript, case by case; add yours there.

Already there for what is asked of others: `unfurl` (a page's metadata, its icon, `canonicalize_url`, `read_capped` for
a body cut at a number of bytes, and the unfurler), `steam` (every form of an id, the Web API, custom names) and
`discord` (an Activity's token within its budget, who is in an instance, the code exchange).

### The crates it uses

Chosen for how long they take to build, what they hold in memory, and whether somebody looks after them.

- **`tokio-postgres`** with **`deadpool-postgres`**. The driver speaks the protocol on the runtime that is there
  already. `sqlx` brings its own macros and three databases, `diesel` a query language and a thread for each query.
- **`redis`**, without its default features. What happens on a lost connection is ours (`redis.rs`): fail at once, as
  Node's does.
- **`hmac`**, **`sha2`**, **`sha1`**, **`base64`**: plain Rust, no OpenSSL to link for musl.
- **`unicode-normalization`** and **`url`** take a name apart and check an address as JavaScript does. The driver and
  Leptos bring both anyway.
- **`ryu-js`** writes a number as JavaScript does. **`getrandom`** is the system's randomness.
- **`libm`** is the logarithm JavaScript has, to the last bit: the system's differs now and then, which reorders a
  ranking.
- **`hyper-rustls`** with **`ring`** for requests to other sites (`outbound.rs`), with the public roots built in. `ring`
  also signs and seals web push.
- No web framework: `hyper` is there, and `endpoint.rs` is what one would be used for. No TLS to the database or Redis:
  they are on the container's own network, and an address that asks for TLS turns the API off.

## What it brings

Measured on 2026-12-30 on one machine of four cores (Postgres, Redis, both servers and `wrk` on it), the release build
against one Node worker, on one database, with a signed-in member unless it says otherwise. Requests a second, and the
time in which half were answered.

| Endpoint                   | Node, one at a time | Rust, one at a time | Node, 16 at once | Rust, 16 at once |
| -------------------------- | ------------------- | ------------------- | ---------------- | ---------------- |
| `/api/viewer`              | 506, 1.8 ms         | 5,996, 0.14 ms      | 701, 21 ms       | 26,805, 0.56 ms  |
| `/api/rmharks`, first page | 388, 2.4 ms         | 1,030, 0.92 ms      | 539, 28 ms       | 4,067, 3.9 ms    |
| `/api/rmharks`, next page  | 211, 4.6 ms         | 509, 1.9 ms         | 320, 48 ms       | 1,948, 8.1 ms    |
| `/api/rmharks`, signed out | 1,279, 0.74 ms      | 12,942, 0.07 ms     | 1,447, 10 ms     | 39,240, 0.40 ms  |
| `/api/rmharks/$id`         | 443, 2.2 ms         | 639, 1.5 ms         | 726, 21 ms       | 3,302, 4.8 ms    |
| `/api/rmharks/$id/comment` | 96, 10 ms           | 111, 8.8 ms         | 236, 66 ms       | 652, 24 ms       |
| `/api/explore`             | 89, 11 ms           | 345, 2.7 ms         | 235, 65 ms       | 1,680, 9.4 ms    |
| `/api/messages`            | 417, 2.2 ms         | 1,283, 0.73 ms      | 699, 22 ms       | 5,971, 2.6 ms    |
| `/api/notifications`       | 455, 2.1 ms         | 2,837, 0.32 ms      | 794, 19 ms       | 25,548, 0.58 ms  |

A Node worker is one thread and Rust uses every core, so the columns for 16 at once also compare one core with four.
What the database does takes as long as before: a long thread asks it some twenty questions one after another.

Pages that Rust draws, with these endpoints in Node (`WEB_RS_API=0`) and in Rust:

| Page, for a member | Node, one at a time | Rust, one at a time | Node, 16 at once | Rust, 16 at once |
| ------------------ | ------------------- | ------------------- | ---------------- | ---------------- |
| `/`                | 35, 26 ms           | 192, 4.6 ms         | 55, 239 ms       | 526, 30 ms       |
| a post             | 44, 21 ms           | 84, 12 ms           | 109, 139 ms      | 381, 41 ms       |
| `/explore`         | 26, 35 ms           | 126, 7.6 ms         | 31, 355 ms       | 290, 53 ms       |
| `/messages`        | 57, 14 ms           | 397, 2.3 ms         | 76, 186 ms       | 1,121, 14 ms     |
| `/library`         | 97, 9.7 ms          | 187, 5.2 ms         | 164, 93 ms       | 515, 31 ms       |

A page is as slow as the slowest thing it asks, so it gains when the last of its asks has moved. Signed out, `/` hardly
changes (2.4 ms), since its answers are kept.

Still asked of Node by those pages: `/api/search`, `/api/analytics/audience`, `/api/settings/blocked`,
`/api/feed/repost-mutes`, `/api/replays/mine`, a group invitation's page, and four whose `GET` writes:

- `/api/predictions` settles markets that are due every few minutes, which pays coins out.
- `/api/scheduled` and `/api/scheduled/capsules` publish what is due. `Fail::Node` when something is, as in
  `endpoints/timeline.rs`, is the way.
- `/api/qotd/today` makes the day's post for its first reader.

`/api/calendar-feed` needs a database of time zones that the crate does not have.

**Memory.** The Rust server holds 72 MB at start, 93 MB after the endpoints above and 114 MB after the pages. The Node
worker went from 366 to 892 MB under the same requests. It stays while it has endpoints to answer.

## Several machines at once

[The ways of working](rust-port.md#several-machines-at-once) hold here too: a branch of your own, commit and push each
handful, no pull request, nothing personal sent anywhere. Beside them:

- Take a batch, `node scripts/web-rs/api-left.mjs <batch>`, and in it one domain at a time, reads before writes. A
  domain's reads and writes belong on one machine: they share the keys they drop.
- A file for each domain. Batches meet only in `crates/endpoints/registry/src/lib.rs`, where git keeps both sides of a merge (delete the
  lines that are then there twice), and in `Build`. After a merge that touches `Build`, run `pnpm web-rs:bridge`.
- What two domains need (how a post is mapped, who may see it, a notification) is a file in `crates/api/src/`, written
  once by the machine that owns it. Ask before you write a second one.
- A second working tree on the same machine: `MACHINE=1` before every `machine.sh` command gives it ports, a database, a
  Redis and a Node app of its own. Its environment is `~/.rmh1/env`.
- A server built by `machine.sh up` goes with the client it built, and a release server with `pnpm web-rs:client`:
  mixed, a signed-in page's script stops as it starts.
- One heavy build at a time. `cargo check -p site-endpoints-people` (the area) answers in seconds and is enough until you compare.

`node scripts/web-rs/api-left.mjs` says what is left of each batch:

| Batch         | What it is                                                                     |
| ------------- | ------------------------------------------------------------------------------ |
| `feed`        | Posts, comments, notifications, search, discovery, settings, creations, news   |
| `communities` | Communities, profiles, follows, events, jams, gifts of attention               |
| `messages`    | Messages, group chats, calls, Discord, RMHTube, music, saves                   |
| `study`       | Med Schools, study, research, the library, reading, the toolbox, Doctrine      |
| `arcade`      | Games, scores, tournaments, achievements                                       |
| `economy`     | Coins, shop, market, gifts, predictions, elections, worlds, RMHLadder          |
| `admin`       | The admin desk, moderation, reports, share pictures, health                    |
| `developer`   | `/api/v1` behind `withDeveloperApi`, keys, connections, AI. That wrapper first |

`feed` goes first: it owns how a post and a person are shown, which four of the others need.
