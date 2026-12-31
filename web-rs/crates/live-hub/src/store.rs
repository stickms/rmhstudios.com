//! The hub's rows, asked and written as its Node handlers do (`server/socket-server/handlers/{call,group-call,spaces}.ts`
//! and `server/shared/session-auth.ts`).

use std::collections::HashSet;

use site_api::db::{Arg, Db};
use site_api::fail::Fail;
use site_api::id;
use site_api::js::{At, Json};

/// A person as a call shows them (`userChipSelect`).
#[derive(Clone, Default)]
pub struct Person {
    pub id: String,
    pub handle: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
}

pub struct SessionRow {
    pub user_id: String,
    pub expires_at: At,
    pub name: Option<String>,
    pub image: Option<String>,
}

pub struct DiscordRow {
    pub user_id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub banned_until: Option<At>,
}

/// What stands between a caller and somebody they would ring.
pub struct CallFacts {
    pub between: crate::rules::Between,
    pub privacy: Option<String>,
    pub answer_mode: Option<String>,
    pub caller_is_admin: bool,
}

/// What stands between an inviter and each of those they would ring into a room.
#[derive(Default)]
pub struct Screen {
    pub blocked: HashSet<String>,
    pub pair_blocks: Vec<(String, String)>,
    /// `userId`, `callPrivacy`, `callAnswerMode`.
    pub prefs: Vec<(String, String, String)>,
    pub follows_inviter: HashSet<String>,
    pub followed_by_inviter: HashSet<String>,
    pub muted_inviter: HashSet<String>,
    pub people: Vec<Person>,
    pub inviter_is_admin: bool,
}

pub struct SpaceRow {
    pub id: String,
    pub host_id: String,
    pub status: String,
    pub record_chat: bool,
    pub pinned: Option<Json>,
    pub private_community: Option<String>,
}

pub struct RoomRow {
    pub id: String,
    pub host_id: String,
    pub origin: &'static str,
    pub community_id: Option<String>,
    pub party_id: Option<String>,
    pub conversation_id: Option<String>,
    pub status: &'static str,
    pub at: At,
    pub peak: i32,
}

pub struct SeatRow {
    pub call_id: String,
    pub user_id: String,
    pub status: &'static str,
    pub joined_at: Option<At>,
    pub left_at: Option<At>,
    pub seconds: i32,
}

type Answer<T> = Result<T, Fail>;

fn first<T>(rows: Vec<T>) -> Option<T> {
    rows.into_iter().next()
}

#[derive(Clone)]
pub struct Store(pub Db);

impl Store {
    async fn exists(&self, name: &'static str, sql: &str, args: site_api::db::Args<'_>) -> Answer<bool> {
        Ok(!self.0.all(name, sql, args).await?.is_empty())
    }

    async fn run(&self, name: &'static str, sql: &str, args: site_api::db::Args<'_>) -> Answer<()> {
        self.0.all(name, sql, args).await.map(drop)
    }

    // ─── Sessions ───

    /// The session of `token`, unless its member is banned.
    pub async fn session(&self, token: &str) -> Answer<Option<SessionRow>> {
        let rows = self
            .0
            .all(
                "live.session",
                r#"select s."userId", s."expiresAt", u."name", u."image" from "session" s
                   join "user" u on u."id" = s."userId"
                   where s."token" = $1 and (u."bannedUntil" is null or u."bannedUntil" <= now()) limit 1"#,
                &[&token],
            )
            .await?;
        first(rows)
            .map(|r| {
                Ok(SessionRow {
                    user_id: r.try_get(0)?,
                    expires_at: r.try_get(1)?,
                    name: r.try_get(2)?,
                    image: r.try_get(3)?,
                })
            })
            .transpose()
    }

    /// The site account linked to a Discord user.
    pub async fn discord_account(&self, discord_id: &str) -> Answer<Option<DiscordRow>> {
        let rows = self
            .0
            .all(
                "live.discord",
                r#"select a."userId", u."name", u."image", u."bannedUntil" from "account" a
                   join "user" u on u."id" = a."userId"
                   where a."providerId" = 'discord' and a."accountId" = $1 limit 1"#,
                &[&discord_id],
            )
            .await?;
        first(rows)
            .map(|r| {
                Ok(DiscordRow {
                    user_id: r.try_get(0)?,
                    name: r.try_get(1)?,
                    image: r.try_get(2)?,
                    banned_until: r.try_get(3)?,
                })
            })
            .transpose()
    }

    /// Whether a vibe of this slug is there to be picked.
    pub async fn vibe_ready(&self, slug: &str) -> Answer<bool> {
        self.exists("live.vibe", r#"select 1 from "vibe_page" where slug = $1 and status = 'ready'"#, &[&slug]).await
    }

    // ─── People ───

    pub async fn person(&self, id: &str) -> Answer<Option<Person>> {
        let rows =
            self.0.all("live.person", r#"select id, handle, name, image from "user" where id = $1"#, &[&id]).await?;
        first(rows).map(|r| person(&r)).transpose()
    }

    pub async fn created_at(&self, id: &str) -> Answer<Option<At>> {
        let rows = self.0.all("live.born", r#"select "createdAt" from "user" where id = $1"#, &[&id]).await?;
        first(rows).map(|r| Ok(r.try_get(0)?)).transpose()
    }

    async fn is_admin(&self, id: &str) -> Answer<bool> {
        self.exists("live.admin", r#"select 1 from "user" where id = $1 and "isAdmin""#, &[&id]).await
    }

    /// Whether there is a block, either way, between `id` and any of `others`.
    pub async fn blocked_with_any(&self, id: &str, others: &[String]) -> Answer<bool> {
        self.exists(
            "live.blockAny",
            r#"select 1 from "user_block" where ("blockerId" = $1 and "blockedId" = any($2))
               or ("blockerId" = any($2) and "blockedId" = $1) limit 1"#,
            &[&id, &others.to_vec()],
        )
        .await
    }

    /// Whether a moderator has timed the member out of messages and chats: when each timeout in force ends.
    pub async fn message_timeouts(&self, user_id: &str, now: At) -> Answer<Vec<Option<At>>> {
        let rows = self
            .0
            .all(
                "live.restricted",
                r#"select "expiresAt" from "feature_restriction" where "userId" = $1 and feature = 'message'
                   and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2)"#,
                &[&user_id, &now],
            )
            .await?;
        rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
    }

    /// The row an invitee finds when they were away.
    pub async fn party_invited(&self, target: &str, actor: &str, party: &str, name: &str) -> Answer<()> {
        let preview: String = format!("{name} invited you to a party").chars().take(280).collect();
        let params = serde_json::json!({ "name": name }).to_string();
        self.run(
            "live.party.invite",
            r#"insert into "notification" (id, "userId", "actorId", type, "entityType", "entityId", preview,
                   "previewKey", "previewParams", link)
               values ($1, $2, $3, 'SYSTEM', 'party', $4, $5, 'party-invite', $6::text::jsonb, '/')"#,
            &[&id::cuid(), &target, &actor, &party, &preview, &params],
        )
        .await?;
        Ok(())
    }

    pub async fn rating(&self, user_id: &str, game: &str) -> Answer<Option<i32>> {
        let rows = self
            .0
            .all(
                "live.rating",
                r#"select rating from "elo_rating" where "userId" = $1 and game = $2"#,
                &[&user_id, &game],
            )
            .await?;
        first(rows).map(|r| Ok(r.try_get(0)?)).transpose()
    }

    // ─── 1:1 calls ───

    pub async fn call_facts(&self, caller: &str, callee: &str, now: At) -> Answer<CallFacts> {
        let blocked = [callee.to_owned()];
        let mute_args: [&dyn Arg; 3] = [&callee, &caller, &now];
        let (blocked, prefs, callee_follows, caller_follows, admin, muted) = tokio::try_join!(
            self.blocked_with_any(caller, &blocked),
            async {
                let rows = self
                    .0
                    .all(
                        "live.callPrefs",
                        r#"select "callPrivacy"::text, "callAnswerMode"::text from "notification_preference"
                           where "userId" = $1"#,
                        &[&callee],
                    )
                    .await?;
                Ok(match first(rows) {
                    Some(r) => (r.try_get::<_, Option<String>>(0)?, r.try_get::<_, Option<String>>(1)?),
                    None => (None, None),
                })
            },
            self.follows(callee, caller),
            self.follows(caller, callee),
            self.is_admin(caller),
            self.exists(
                "live.callMute",
                r#"select 1 from "call_mute" where "userId" = $1 and "mutedUserId" = $2 and "until" > $3 limit 1"#,
                &mute_args,
            ),
        )?;
        Ok(CallFacts {
            between: crate::rules::Between { blocked, muted, callee_follows, caller_follows },
            privacy: prefs.0,
            answer_mode: prefs.1,
            caller_is_admin: admin,
        })
    }

    pub async fn follows(&self, follower: &str, following: &str) -> Answer<bool> {
        self.exists(
            "live.follows",
            r#"select 1 from "follow" where "followerId" = $1 and "followingId" = $2 limit 1"#,
            &[&follower, &following],
        )
        .await
    }

    pub async fn create_call(&self, caller: &str, callee: &str, conversation: Option<&str>) -> Answer<String> {
        let id = id::cuid();
        self.run(
            "live.call.create",
            r#"insert into "call" (id, "callerId", "calleeId", "conversationId", status)
               values ($1, $2, $3, $4, 'RINGING')"#,
            &[&id, &caller, &callee, &conversation.map(str::to_owned)],
        )
        .await?;
        Ok(id)
    }

    pub async fn call_connected(&self, id: &str, at: At) -> Answer<()> {
        self.run(
            "live.call.connected",
            r#"update "call" set status = 'CONNECTED', "connectedAt" = $2 where id = $1 and status = 'RINGING'"#,
            &[&id, &at],
        )
        .await
    }

    pub async fn call_ended(
        &self,
        id: &str,
        status: &str,
        ended: At,
        seconds: i32,
        connected: Option<At>,
    ) -> Answer<()> {
        self.run(
            "live.call.ended",
            r#"update "call" set status = $2::text::"CallStatus", "endedAt" = $3, "durationSec" = $4,
               "connectedAt" = coalesce($5, "connectedAt") where id = $1"#,
            &[&id, &status, &ended, &seconds, &connected],
        )
        .await
    }

    // ─── Group calls ───

    pub async fn screen(&self, inviter: &str, invitees: &[String], others: &[String], now: At) -> Answer<Screen> {
        let (ids, others) = (invitees.to_vec(), others.to_vec());
        let (blocks, pair_blocks, prefs, follows, followed_by, people, admin, mutes) = tokio::try_join!(
            self.pairs(
                "live.screen.blocks",
                r#"select "blockerId", "blockedId" from "user_block" where ("blockerId" = $1 and "blockedId" = any($2))
                   or ("blockerId" = any($2) and "blockedId" = $1)"#,
                [&inviter, &ids],
            ),
            self.pairs(
                "live.screen.pairBlocks",
                r#"select "blockerId", "blockedId" from "user_block" where ("blockerId" = any($1) and "blockedId" = any($2))
                   or ("blockerId" = any($2) and "blockedId" = any($1))"#,
                [&ids, &others],
            ),
            async {
                let rows = self
                    .0
                    .all(
                        "live.screen.prefs",
                        r#"select "userId", "callPrivacy"::text, "callAnswerMode"::text from "notification_preference"
                           where "userId" = any($1)"#,
                        &[&ids],
                    )
                    .await?;
                rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?))).collect::<Answer<Vec<_>>>()
            },
            self.texts(
                "live.screen.follows",
                r#"select "followerId" from "follow" where "followerId" = any($1) and "followingId" = $2"#,
                [&ids, &inviter],
            ),
            self.texts(
                "live.screen.followedBy",
                r#"select "followingId" from "follow" where "followerId" = $1 and "followingId" = any($2)"#,
                [&inviter, &ids],
            ),
            async {
                let rows = self
                    .0
                    .all("live.screen.people", r#"select id, handle, name, image from "user" where id = any($1)"#, &[&ids])
                    .await?;
                rows.iter().map(person).collect::<Answer<Vec<_>>>()
            },
            self.is_admin(inviter),
            self.texts(
                "live.screen.mutes",
                r#"select "userId" from "call_mute" where "userId" = any($1) and "mutedUserId" = $2 and "until" > $3"#,
                [&ids, &inviter, &now],
            ),
        )?;
        Ok(Screen {
            blocked: blocks.into_iter().map(|(a, b)| if a == inviter { b } else { a }).collect(),
            pair_blocks,
            prefs,
            follows_inviter: follows.into_iter().collect(),
            followed_by_inviter: followed_by.into_iter().collect(),
            muted_inviter: mutes.into_iter().collect(),
            people,
            inviter_is_admin: admin,
        })
    }

    async fn texts<const N: usize>(&self, name: &'static str, sql: &str, args: [&dyn Arg; N]) -> Answer<Vec<String>> {
        self.0.all(name, sql, &args).await?.iter().map(|r| Ok(r.try_get(0)?)).collect()
    }

    async fn pairs<const N: usize>(
        &self,
        name: &'static str,
        sql: &str,
        args: [&dyn Arg; N],
    ) -> Answer<Vec<(String, String)>> {
        self.0.all(name, sql, &args).await?.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
    }

    /// Whether the DM thread is one `user_id` is in.
    pub async fn own_thread(&self, chat: &str, user_id: &str) -> Answer<bool> {
        self.exists(
            "live.thread",
            r#"select 1 from "chat" c where c.id = $1 and c.kind = 'dm'
               and exists (select 1 from "chat_member" m where m."chatId" = c.id and m."userId" = $2)"#,
            &[&chat, &user_id],
        )
        .await
    }

    pub async fn is_community_member(&self, community: &str, user_id: &str) -> Answer<bool> {
        self.exists(
            "live.member",
            r#"select 1 from "community_member" where "communityId" = $1 and "userId" = $2"#,
            &[&community, &user_id],
        )
        .await
    }

    /// Which of `ids` are members of the community.
    pub async fn members_among(&self, community: &str, ids: &[String]) -> Answer<HashSet<String>> {
        let found = self
            .texts(
                "live.members",
                r#"select "userId" from "community_member" where "communityId" = $1 and "userId" = any($2)"#,
                [&community, &ids.to_vec()],
            )
            .await?;
        Ok(found.into_iter().collect())
    }

    /// The host of a profile room that is live.
    pub async fn profile_room_host(&self, room: &str) -> Answer<Option<String>> {
        let hosts = self
            .texts(
                "live.profileRoom",
                r#"select "hostId" from "group_call" where id = $1 and origin = 'PROFILE' and status = 'ACTIVE'
                   and "endedAt" is null and title is not null"#,
                [&room],
            )
            .await?;
        Ok(first(hosts))
    }

    pub async fn live_space_of(&self, community: &str) -> Answer<Option<String>> {
        let ids = self
            .texts(
                "live.communitySpace",
                r#"select id from "group_call" where "communityId" = $1 and origin = 'COMMUNITY' and status = 'ACTIVE'
                   and "endedAt" is null and title is not null order by "startedAt" desc, id limit 1"#,
                [&community],
            )
            .await?;
        Ok(first(ids))
    }

    pub async fn create_room(&self, room: &RoomRow) -> Answer<()> {
        self.run(
            "live.room.create",
            r#"insert into "group_call" (id, "hostId", origin, "communityId", "partyId", "conversationId", status,
               "createdAt", "startedAt", "peakParticipants")
               values ($1, $2, $3::text::"GroupCallOrigin", $4, $5, $6, $7::text::"GroupCallStatus", $8, $8, $9)"#,
            &[
                &room.id,
                &room.host_id,
                &room.origin,
                &room.community_id,
                &room.party_id,
                &room.conversation_id,
                &room.status,
                &room.at,
                &room.peak,
            ],
        )
        .await
    }

    /// An adopted room's only write: the peak, and only upward.
    pub async fn room_peak(&self, id: &str, peak: i32) -> Answer<()> {
        self.run(
            "live.room.peak",
            r#"update "group_call" set "peakParticipants" = $2 where id = $1 and "peakParticipants" < $2"#,
            &[&id, &peak],
        )
        .await
    }

    pub async fn room_progress(&self, id: &str, peak: i32) -> Answer<()> {
        self.run(
            "live.room.progress",
            r#"update "group_call" set status = 'ACTIVE', "peakParticipants" = $2 where id = $1"#,
            &[&id, &peak],
        )
        .await
    }

    pub async fn room_ended(&self, id: &str, status: &str, at: At, peak: i32) -> Answer<()> {
        self.run(
            "live.room.ended",
            r#"update "group_call" set status = $2::text::"GroupCallStatus", "endedAt" = $3, "peakParticipants" = $4
               where id = $1"#,
            &[&id, &status, &at, &peak],
        )
        .await
    }

    pub async fn seat(&self, seat: &SeatRow) -> Answer<()> {
        self.run(
            "live.seat",
            r#"insert into "group_call_participant" ("callId", "userId", status, "joinedAt", "leftAt", "durationSec")
               values ($1, $2, $3::text::"GroupCallParticipantStatus", $4, $5, $6)
               on conflict ("callId", "userId") do update
               set status = excluded.status, "joinedAt" = excluded."joinedAt", "leftAt" = excluded."leftAt",
                   "durationSec" = excluded."durationSec""#,
            &[&seat.call_id, &seat.user_id, &seat.status, &seat.joined_at, &seat.left_at, &seat.seconds],
        )
        .await
    }

    /// `reconcileOrphanedGroupCalls`: closes the rooms a dead process left open. How many there were.
    pub async fn close_orphans(&self, before: At) -> Answer<usize> {
        let now = At::now();
        let tx = self.0.begin().await?;
        let rows = tx
            .all(
                "live.orphans",
                r#"select id from "group_call" g where "endedAt" is null and status in ('ACTIVE', 'RINGING')
                   and "createdAt" < $1 and (title is null or exists
                     (select 1 from "group_call_participant" p where p."callId" = g.id and p.status = 'JOINED'))
                   order by id limit 200"#,
                &[&before],
            )
            .await?;
        let ids = rows.iter().map(|r| Ok(r.try_get::<_, String>(0)?)).collect::<Answer<Vec<_>>>()?;
        if ids.is_empty() {
            return Ok(0);
        }
        tx.all(
            "live.orphans.left",
            r#"update "group_call_participant" set status = 'LEFT', "leftAt" = $2, "durationSec" =
               case when "joinedAt" is null then 0
               else greatest(0, floor(extract(epoch from ($2 - "joinedAt")) + 0.5))::int end
               where "callId" = any($1) and status = 'JOINED'"#,
            &[&ids, &now],
        )
        .await?;
        tx.all(
            "live.orphans.missed",
            r#"update "group_call_participant" set status = 'MISSED', "leftAt" = $2
               where "callId" = any($1) and status = 'INVITED'"#,
            &[&ids, &now],
        )
        .await?;
        for (was, becomes) in [("RINGING", "MISSED"), ("ACTIVE", "ENDED")] {
            tx.all(
                "live.orphans.ended",
                r#"update "group_call" set status = $3::text::"GroupCallStatus", "endedAt" = $2 where id = any($1)
                   and title is null and "endedAt" is null and status = $4::text::"GroupCallStatus""#,
                &[&ids, &now, &becomes, &was],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(ids.len())
    }

    // ─── Live rooms (Spaces) ───

    /// The titled room `id`, so that an untitled voice call is never opened as a Space.
    pub async fn space(&self, id: &str) -> Answer<Option<SpaceRow>> {
        let rows = self
            .0
            .all(
                "live.space",
                r#"select g.id, g."hostId", g.status::text, g."recordChat", g.pinned,
                   case when c."isPrivate" then g."communityId" end
                   from "group_call" g left join "community" c on c.id = g."communityId"
                   where g.id = $1 and g.title is not null limit 1"#,
                &[&id],
            )
            .await?;
        first(rows)
            .map(|r| {
                Ok(SpaceRow {
                    id: r.try_get(0)?,
                    host_id: r.try_get(1)?,
                    status: r.try_get(2)?,
                    record_chat: r.try_get(3)?,
                    pinned: r.try_get(4)?,
                    private_community: r.try_get(5)?,
                })
            })
            .transpose()
    }

    pub async fn space_message(&self, room: &str, user_id: &str, body: &str) -> Answer<()> {
        self.run(
            "live.space.message",
            r#"insert into "group_call_message" (id, "callId", "userId", body) values ($1, $2, $3, $4)"#,
            &[&id::uuid_v7(), &room, &user_id, &body],
        )
        .await
    }

    pub async fn space_pin(&self, room: &str, pinned: Option<Json>) -> Answer<()> {
        self.run("live.space.pin", r#"update "group_call" set pinned = $2 where id = $1"#, &[&room, &pinned]).await
    }

    pub async fn space_end(&self, room: &str) -> Answer<()> {
        self.run(
            "live.space.end",
            r#"update "group_call" set status = 'ENDED', "endedAt" = $2 where id = $1"#,
            &[&room, &At::now()],
        )
        .await
    }
}

fn person(row: &tokio_postgres::Row) -> Answer<Person> {
    Ok(Person { id: row.try_get(0)?, handle: row.try_get(1)?, name: row.try_get(2)?, image: row.try_get(3)? })
}
