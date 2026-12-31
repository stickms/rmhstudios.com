//! The fan-outs fed by a request: who is told of one thing that was published.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use site_api::db::Args;
use site_api::fail::Fail;
use site_api::id;
use site_api::js::{self, At};
use site_api::notify::{self, Category, Notice, Preview};

use super::fanout::{self, Batch, Fanout, Run};
use super::{system, tell};
use crate::Ctx;

/// The first column of each row.
pub(super) async fn texts(ctx: &Ctx, name: &'static str, sql: &str, args: Args<'_>) -> Result<Vec<String>, Fail> {
    let rows = ctx.db.all(name, sql, args).await?;
    rows.iter().map(|row| row.try_get(0).map_err(Fail::from)).collect()
}

fn field<'a>(data: &'a Value, name: &str) -> Option<&'a str> {
    data.get(name).and_then(Value::as_str).filter(|value| !value.is_empty())
}

/// Those of `ids` blocked with `actor`, in either direction.
async fn blocked_with(ctx: &Ctx, actor: &str, ids: &[String]) -> Result<HashSet<String>, Fail> {
    let found = texts(
        ctx,
        "jobs.blockedWith",
        r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end from user_block
           where ("blockerId" = $1 and "blockedId" = any($2)) or ("blockedId" = $1 and "blockerId" = any($2))"#,
        &[&actor, &ids.to_vec()],
    )
    .await?;
    Ok(found.into_iter().collect())
}

/// `notifyPreview`: one line, at most 120 code points.
fn preview_of(body: &str) -> String {
    let line = body.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 120 { line } else { line.chars().take(119).chain(['…']).collect() }
}

/// `runEventUpdateFanout` (`lib/events/updates.server.ts`).
struct EventUpdate<'a> {
    ctx: &'a Ctx,
    event: String,
    occurrence: Option<At>,
    recurring: bool,
    author: String,
    preview: String,
    link: String,
    audience: Option<Vec<String>>,
}

impl EventUpdate<'_> {
    /// `audienceFor` and `audienceOf`: never someone whose answer is `no`.
    async fn answered(&self) -> Result<Vec<String>, Fail> {
        let target = self.occurrence.filter(|_| self.recurring);
        let filter = if target.is_some() {
            r#"("occurrenceAt" = $2 or "occurrenceAt" = $3)"#
        } else {
            "status in ('going', 'maybe', 'waitlist') and $2::timestamp is not distinct from $2 and $3::timestamp is not distinct from $3"
        };
        let rows = self
            .ctx
            .db
            .all(
                "jobs.eventAnswers",
                &format!(
                    r#"select "userId", status, "occurrenceAt", "everyTime" from rsvp
                       where "eventId" = $1 and {filter} limit 5000"#
                ),
                &[&self.event, &At(0), &target.unwrap_or(At(0))],
            )
            .await?;
        let mut people: HashSet<String> = HashSet::new();
        let mut standing: Vec<(String, String)> = Vec::new();
        let mut dated: Vec<(String, String)> = Vec::new();
        for row in rows {
            let (user, status): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            let (at, every): (At, bool) = (row.try_get(2)?, row.try_get(3)?);
            let coming = status == "going" || status == "maybe";
            if status == "waitlist" || (target.is_none() && coming) {
                people.insert(user.clone());
            }
            if at.0 == 0 && every {
                standing.push((user.clone(), status.clone()));
            }
            if target.is_some_and(|target| target.0 == at.0) {
                dated.push((user, status));
            }
        }
        if target.is_some() {
            // `effectiveAttendance`: the date's answer overrides the standing one.
            let mut here: HashMap<String, bool> = HashMap::new();
            for (user, status) in standing.into_iter().filter(|(_, s)| s == "going" || s == "maybe").chain(dated) {
                here.insert(user, status == "going" || status == "maybe");
            }
            people.extend(here.into_iter().filter(|(_, coming)| *coming).map(|(user, _)| user));
        }
        let mut people: Vec<String> = people.into_iter().collect();
        people.sort_unstable();
        Ok(people)
    }
}

impl Fanout for EventUpdate<'_> {
    async fn step(&mut self, cursor: Option<&str>, _scanned: i32) -> Result<Batch, Fail> {
        if self.audience.is_none() {
            self.audience = Some(self.answered().await?);
        }
        let all = self.audience.as_deref().unwrap_or_default();
        let rest: Vec<&String> = all.iter().filter(|id| cursor.is_none_or(|cursor| id.as_str() > cursor)).collect();
        let ids: Vec<String> = rest.iter().take(200).map(|id| (*id).clone()).collect();
        let mut out = blocked_with(self.ctx, &self.author, &ids).await?;
        out.extend(
            texts(
                self.ctx,
                "jobs.bannedAmong",
                r#"select id from "user" where id = any($1) and "bannedUntil" > $2"#,
                &[&ids, &self.ctx.now],
            )
            .await?,
        );
        Ok(Batch {
            recipients: ids.iter().filter(|id| **id != self.author && !out.contains(*id)).cloned().collect(),
            collapse: Vec::new(),
            last_id: ids.last().cloned(),
            scanned: ids.len() as i32,
            done: rest.len() <= 200,
        })
    }

    async fn send(&mut self, recipients: &[String], _collapse: &[String]) -> Result<(), Fail> {
        for user in recipients {
            let notice = system(user, ("event_update", &self.event), Preview::Text(&self.preview), &self.link);
            tell(self.ctx, &Notice { actor: Some(&self.author), ..notice }).await?;
        }
        Ok(())
    }
}

pub async fn event_update(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(update) = field(data, "updateId") else { return Ok(()) };
    let row = ctx
        .db
        .one(
            "jobs.eventUpdate",
            r#"select u."authorId", u.body, u."occurrenceAt", e.id, coalesce(e.recurrence in ('D', 'W', 'M'), false),
                 e."canceledAt" is not null
               from event_update u join event e on e.id = u."eventId" where u.id = $1 and u."deletedAt" is null"#,
            &[&update],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let author: Option<String> = row.try_get(0)?;
    let Some(author) = author.filter(|_| !row.try_get::<_, bool>(5).unwrap_or(true)) else { return Ok(()) };
    ctx.db
        .all(
            "jobs.eventUpdateNotified",
            r#"update event_update set "notifiedAt" = $2 where id = $1 and "notifiedAt" is null and "deletedAt" is null"#,
            &[&update, &ctx.now],
        )
        .await?;
    let mut spec = EventUpdate {
        ctx,
        event: row.try_get(3)?,
        occurrence: row.try_get(2)?,
        recurring: row.try_get(4)?,
        author,
        preview: preview_of(&row.try_get::<_, String>(1)?),
        link: format!("/calendar#update-{update}"),
        audience: None,
    };
    let (entity, link) = ("event_update", spec.link.clone());
    fanout::run(ctx, &Run { kind: "event-update", subject: update, entity_type: entity, link: &link }, &mut spec).await
}

/// `runTubePartyFanout` (`lib/rmhtube/subscriptions.server.ts`).
struct TubeParty<'a> {
    ctx: &'a Ctx,
    room: &'a str,
    host: String,
    host_name: String,
    title: String,
    starts: At,
    link: String,
}

impl Fanout for TubeParty<'_> {
    async fn step(&mut self, cursor: Option<&str>, scanned: i32) -> Result<Batch, Fail> {
        let take = i64::from((5000 - scanned).min(200));
        if take <= 0 {
            return Ok(Batch::nobody());
        }
        let rows = self
            .ctx
            .db
            .all(
                "jobs.tubeSubscribers",
                r#"select s."subscriberId",
                     u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $4)
                   from rmhtube_subscription s join "user" u on u.id = s."subscriberId"
                   where s."channelId" = $1 and ($2::text is null or s."subscriberId" > $2)
                   order by s."subscriberId" asc limit $3"#,
                &[&self.host, &cursor, &take, &self.ctx.now],
            )
            .await?;
        let mut ids = Vec::new();
        let mut reachable = Vec::new();
        for row in &rows {
            let id: String = row.try_get(0)?;
            if row.try_get::<_, bool>(1)? {
                reachable.push(id.clone());
            }
            ids.push(id);
        }
        let Some(last) = ids.last().cloned() else { return Ok(Batch::nobody()) };
        let mut out = blocked_with(self.ctx, &self.host, &ids).await?;
        out.extend(
            texts(
                self.ctx,
                "jobs.tubeGoing",
                r#"select "userId" from rmhtube_room_rsvp where "roomId" = $1 and "userId" = any($2)"#,
                &[&self.room, &ids],
            )
            .await?,
        );
        reachable.retain(|id| !out.contains(id));
        let read = ids.len() as i32;
        Ok(Batch {
            recipients: reachable,
            collapse: Vec::new(),
            last_id: Some(last),
            scanned: read,
            done: i64::from(read) < take || scanned + read >= 5000,
        })
    }

    async fn send(&mut self, recipients: &[String], _collapse: &[String]) -> Result<(), Fail> {
        for user in recipients {
            let preview = Preview::key(
                "tube-party-scheduled",
                vec![
                    ("host", self.host_name.as_str().into()),
                    ("title", self.title.as_str().into()),
                    ("startsAt", self.starts.into()),
                ],
            );
            let notice = system(user, ("rmhtube_party", self.room), preview, &self.link);
            tell(self.ctx, &Notice { category: Some(Category::Events), ..notice }).await?;
        }
        Ok(())
    }
}

pub async fn tube_party(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(room) = field(data, "roomId") else { return Ok(()) };
    let row = ctx
        .db
        .one(
            "jobs.tubeRoom",
            r#"select r.name, r."hostId", r."scheduledFor", coalesce(p."displayName", u.name, u.handle, 'Someone')
               from rmhtube_room r join "user" u on u.id = r."hostId" left join user_profile p on p."userId" = u.id
               where r.id = $1 and r."isPublic" and r."closedAt" is null and r."scheduledFor" > $2
                 and u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)"#,
            &[&room, &ctx.now],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let name: Option<String> = row.try_get(0)?;
    let title = name.as_deref().map(js::trim).filter(|name| !name.is_empty()).unwrap_or("Watch party");
    let link = format!("/rmhtube/party/{room}");
    let mut spec = TubeParty {
        ctx,
        room,
        host: row.try_get(1)?,
        host_name: row.try_get(3)?,
        title: title.to_owned(),
        starts: row.try_get(2)?,
        link: link.clone(),
    };
    fanout::run(ctx, &Run { kind: "tube-party", subject: room, entity_type: "rmhtube_party", link: &link }, &mut spec)
        .await
}

/// `runStoryArticleFanout` (`lib/reading/story-follows.server.ts`).
struct Story<'a> {
    ctx: &'a Ctx,
    story: &'a str,
    slug: String,
    article: String,
    story_title: String,
    article_title: String,
    link: String,
}

impl Fanout for Story<'_> {
    async fn step(&mut self, cursor: Option<&str>, scanned: i32) -> Result<Batch, Fail> {
        let take = i64::from((50_000 - scanned).min(200));
        if take <= 0 {
            return Ok(Batch::nobody());
        }
        let rows = self
            .ctx
            .db
            .all(
                "jobs.storyFollowers",
                r#"select u.id, u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $5)
                   from "user" u where ($3::text is null or u.id > $3) and (
                     exists (select 1 from news_story_follow f where f."userId" = u.id and f."storyId" = $1)
                     or exists (select 1 from reading_subscription s where s."userId" = u.id and s.kind = 'news_story'
                       and s.target = $2 and s."inApp"))
                   order by u.id asc limit $4"#,
                &[&self.story, &self.slug, &cursor, &take, &self.ctx.now],
            )
            .await?;
        let mut last = None;
        let mut reachable = Vec::new();
        for row in &rows {
            let id: String = row.try_get(0)?;
            if row.try_get::<_, bool>(1)? {
                reachable.push(id.clone());
            }
            last = Some(id);
        }
        if last.is_none() {
            return Ok(Batch::nobody());
        }
        // Whoever was already told of the article itself is not told again.
        let told: HashSet<String> = texts(
            self.ctx,
            "jobs.storyTold",
            r#"select "userId" from notification
               where "userId" = any($1) and "entityType" = 'news_article' and "entityId" = $2"#,
            &[&reachable, &self.article],
        )
        .await?
        .into_iter()
        .collect();
        reachable.retain(|id| !told.contains(id));
        let read = rows.len() as i32;
        Ok(Batch {
            recipients: reachable,
            collapse: Vec::new(),
            last_id: last,
            scanned: read,
            done: i64::from(read) < take || scanned + read >= 50_000,
        })
    }

    async fn send(&mut self, recipients: &[String], _collapse: &[String]) -> Result<(), Fail> {
        for user in recipients {
            let preview = Preview::key(
                "news-story-article",
                vec![("story", self.story_title.as_str().into()), ("title", self.article_title.as_str().into())],
            );
            tell(self.ctx, &system(user, ("news_story", self.story), preview, &self.link)).await?;
        }
        Ok(())
    }
}

pub async fn story_article(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let (Some(story), Some(article)) = (field(data, "storyId"), field(data, "articleSlug")) else { return Ok(()) };
    let row = ctx
        .db
        .one(
            "jobs.storyArticle",
            r#"select s.title, s.slug, a.id, a.title from news_story_article l
                 join news_story s on s.id = l."storyId" join news_article a on a.slug = l."articleSlug"
               where l."articleSlug" = $1 and l."storyId" = $2 and a.status = 'PUBLISHED'"#,
            &[&article, &story],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let link = format!("/news/{article}");
    let subject = format!("{story}:{article}");
    let mut spec = Story {
        ctx,
        story,
        story_title: row.try_get(0)?,
        slug: row.try_get(1)?,
        article: row.try_get(2)?,
        article_title: row.try_get(3)?,
        link: link.clone(),
    };
    let run = Run { kind: "news-story-article", subject: &subject, entity_type: "news_story", link: &link };
    fanout::run(ctx, &run, &mut spec).await
}

/// `runPostAlertFanout` (`lib/communities/post-alerts.server.ts`).
struct PostAlert<'a> {
    ctx: &'a Ctx,
    community: String,
    community_name: String,
    author: String,
    author_name: String,
    link: String,
    /// The unread alert of the community each member of this batch has, to be reworded.
    unread: HashMap<String, String>,
}

impl Fanout for PostAlert<'_> {
    async fn step(&mut self, cursor: Option<&str>, scanned: i32) -> Result<Batch, Fail> {
        let take = i64::from((5000 - scanned).min(500));
        if take <= 0 {
            return Ok(Batch::nobody());
        }
        let rows = self
            .ctx
            .db
            .all(
                "jobs.alertMembers",
                r#"select m."userId", coalesce(u."bannedUntil" > $5, false) from community_member m
                     join "user" u on u.id = m."userId"
                   where m."communityId" = $1 and m."postAlerts" = 'all' and m."userId" <> $2
                     and ($3::text is null or m."userId" > $3) order by m."userId" asc limit $4"#,
                &[&self.community, &self.author, &cursor, &take, &self.ctx.now],
            )
            .await?;
        let mut ids = Vec::new();
        let mut unbanned = Vec::new();
        for row in &rows {
            let id: String = row.try_get(0)?;
            if !row.try_get::<_, bool>(1)? {
                unbanned.push(id.clone());
            }
            ids.push(id);
        }
        let Some(last) = ids.last().cloned() else { return Ok(Batch::nobody()) };
        let mut out = blocked_with(self.ctx, &self.author, &ids).await?;
        out.extend(
            texts(
                self.ctx,
                "jobs.alertMutes",
                r#"select "muterId" from user_mute where "mutedId" = $1 and "muterId" = any($2)
                     and ("expiresAt" is null or "expiresAt" > $3)"#,
                &[&self.author, &ids, &self.ctx.now],
            )
            .await?,
        );
        let recent = self
            .ctx
            .db
            .all(
                "jobs.alertUnread",
                r#"select "userId", id from notification where "userId" = any($1) and type = 'SYSTEM'
                     and "entityType" = 'community_post' and "entityId" = $2 and not read and "createdAt" >= $3"#,
                &[&ids, &self.community, &At(self.ctx.now.0 - 30 * 60_000)],
            )
            .await?;
        self.unread = recent.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect::<Result<_, Fail>>()?;
        unbanned.retain(|id| !out.contains(id));
        let (collapse, fresh) = unbanned.into_iter().partition(|id| self.unread.contains_key(id));
        let read = ids.len() as i32;
        Ok(Batch {
            recipients: fresh,
            collapse,
            last_id: Some(last),
            scanned: read,
            done: i64::from(read) < take || scanned + read >= 5000,
        })
    }

    async fn send(&mut self, recipients: &[String], collapse: &[String]) -> Result<(), Fail> {
        let ids: Vec<String> = collapse.iter().filter_map(|user| self.unread.get(user).cloned()).collect();
        if !ids.is_empty() {
            let app = self.ctx.app().await?;
            let preview = Preview::key(
                "community-post-alerts-collapsed",
                vec![("community", self.community_name.as_str().into())],
            );
            let (text, key, params) = notify::columns(app, &preview)?;
            self.ctx
                .db
                .all(
                    "jobs.alertCollapse",
                    r#"update notification set preview = $2, "previewKey" = $3, "previewParams" = $4 where id = any($1)"#,
                    &[&ids, &text.as_deref().map(|text| js::head(text, 280)), &key, &params],
                )
                .await?;
        }
        for user in recipients {
            let preview = Preview::key(
                "community-post-alert",
                vec![("author", self.author_name.as_str().into()), ("community", self.community_name.as_str().into())],
            );
            tell(self.ctx, &system(user, ("community_post", &self.community), preview, &self.link)).await?;
        }
        Ok(())
    }
}

pub async fn post_alerts(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(post) = field(data, "postId") else { return Ok(()) };
    let row = ctx
        .db
        .one(
            "jobs.alertPost",
            r#"select p."userId", c.id, c.name, coalesce(pr."displayName", u.name, u.handle, 'Someone'),
                 coalesce(u.handle, u.id)
               from rmheet p join "user" u on u.id = p."userId" left join user_profile pr on pr."userId" = u.id
                 join community c on c.id = p."communityId"
               where p.id = $1 and p."deletedAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)"#,
            &[&post, &ctx.now],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    ctx.db
        .all(
            "jobs.alertRun",
            r#"insert into community_post_alert_run ("postId") values ($1) on conflict do nothing"#,
            &[&post],
        )
        .await?;
    let link = format!("/u/{}/post/{post}", row.try_get::<_, String>(4)?);
    let mut spec = PostAlert {
        ctx,
        author: row.try_get(0)?,
        community: row.try_get(1)?,
        community_name: row.try_get(2)?,
        author_name: row.try_get(3)?,
        link: link.clone(),
        unread: HashMap::new(),
    };
    fanout::run(ctx, &Run { kind: "post-alert", subject: post, entity_type: "community_post", link: &link }, &mut spec)
        .await
}

/// `fanOutGameUpdate` (`lib/arcade/updates.server.ts`): inbox rows written directly, with no push.
pub async fn game_update(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let (Some(game_id), Some(kind)) = (field(data, "gameId"), field(data, "kind")) else { return Ok(()) };
    let app = ctx.app().await?;
    let Some(game) = app.build.games.get(game_id) else { return Ok(()) };
    let (entity_type, entity_id, preview, link, except) = if kind == "update" {
        let Some(note) = field(data, "noteId") else { return Ok(()) };
        let row = ctx
            .db
            .one(
                "jobs.patchNote",
                r#"select version, title from game_patch_note where id = $1 and "gameId" = $2"#,
                &[&note, &game_id],
            )
            .await?;
        let Some(row) = row else { return Ok(()) };
        let (version, title): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let params = vec![("game", game.title.as_str().into()), ("version", version.into()), ("title", title.into())];
        ("game_update", note, Preview::key("game-updated", params), format!("/games/{game_id}/updates"), None)
    } else {
        let Some(guide) = field(data, "guideId") else { return Ok(()) };
        // A guide a moderator removed tells nobody.
        let row = ctx
            .db
            .one(
                "jobs.guide",
                r#"select title, "authorId" from game_guide
                   where id = $1 and "gameId" = $2 and published and "moderatedAt" is null"#,
                &[&guide, &game_id],
            )
            .await?;
        let Some(row) = row else { return Ok(()) };
        let (title, author): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let params = vec![("game", game.title.as_str().into()), ("title", title.into())];
        let link = format!("/games/{game_id}/guides/{guide}");
        ("game_guide", guide, Preview::key("game-guide-new", params), link, Some(author))
    };
    let (text, key, params) = notify::columns(app, &preview)?;
    let text = text.as_deref().map(|text| js::head(text, 280));

    let mut after: Option<String> = None;
    loop {
        let followers = texts(
            ctx,
            "jobs.gameFollowers",
            r#"select "userId" from game_follow where "gameId" = $1 and ($2::text is null or "userId" > $2)
               order by "userId" asc limit 1000"#,
            &[&game_id, &after],
        )
        .await?;
        let Some(last) = followers.last().cloned() else { break };
        after = Some(last);
        let full = followers.len() == 1000;
        let mut ids = followers;
        if let Some(author) = except.as_deref() {
            // `reachableRecipients`.
            let mut out = blocked_with(ctx, author, &ids).await?;
            out.insert(author.to_owned());
            out.extend(
                texts(
                    ctx,
                    "jobs.guideMutes",
                    r#"select "muterId" from user_mute where "mutedId" = $1 and "muterId" = any($2)
                         and ("expiresAt" is null or "expiresAt" > $3)
                       union select id from "user" where id = any($2)
                         and ("bannedUntil" > $3 or "deletionScheduledAt" is not null)"#,
                    &[&author, &ids, &ctx.now],
                )
                .await?,
            );
            ids.retain(|id| !out.contains(id));
        }
        if !ids.is_empty() {
            let skip: HashSet<String> = texts(
                ctx,
                "jobs.gameSkip",
                r#"select "userId" from notification_preference where "userId" = any($1) and not system
                   union select "userId" from notification where "userId" = any($1) and type = 'SYSTEM'
                     and "entityType" = $2 and "entityId" = $3"#,
                &[&ids, &entity_type, &entity_id],
            )
            .await?
            .into_iter()
            .collect();
            ids.retain(|id| !skip.contains(id));
        }
        if !ids.is_empty() {
            // One statement for the batch, as `createMany`.
            let rows: Vec<String> = ids.iter().map(|_| id::cuid()).collect();
            ctx.db
                .all(
                    "jobs.gameNotices",
                    r#"insert into notification (id, "userId", "actorId", type, "entityType", "entityId", preview,
                         "previewKey", "previewParams", link)
                       select n.id, n.user_id, $3, 'SYSTEM', $4, $5, $6, $7, $8, $9
                       from unnest($1::text[], $2::text[]) as n(id, user_id)"#,
                    &[&rows, &ids, &except, &entity_type, &entity_id, &text, &key, &params, &link],
                )
                .await?;
            for user in &ids {
                notify::adjust_unread(app, user, 1).await;
            }
        }
        if !full {
            break;
        }
    }
    Ok(())
}
