//! What direct messages and group chats have in common (`lib/chat/chat.server.ts`, `lib/messages/message-view.ts`,
//! `lib/messages/requests.ts`, `lib/chat-plus/access.server.ts`).
//!
//! A direct conversation and a group are rows of one table and their ids look alike, so **every lookup names the
//! kind**. Whoever reads a chat goes through here.

use std::collections::HashSet;

use tokio_postgres::Row;

use crate::App;
use crate::db::Sql;
use crate::fail::Fail;
use crate::js::{self, At, DAY};

/// `liveMessages()`: of the messages `m`, those whose time is not up. `now` is the place of the moment asked about.
pub fn live(m: &str, now: &str) -> String {
    format!(r#"({m}."expiresAt" is null or {m}."expiresAt" > {now})"#)
}

/// `dmsOf` and `inboxVisibleTo`: the direct conversations `c` that `member` is in and may see in their inbox. One whose
/// request waits for them is in the Requests folder alone, and one they declined is nowhere until they write in it.
pub fn inbox(sql: &mut Sql, c: &str, member: &str) {
    let me = sql.arg(member.to_owned());
    sql.push(&format!(
        r#" {c}.kind = 'dm' and exists (select 1 from chat_member im where im."chatId" = {c}.id and im."userId" = {me})
        and not exists (select 1 from message_request ir where ir."chatId" = {c}.id and ir."recipientId" = {me}
            and ir.status in ('pending', 'draft'))
        and (not exists (select 1 from message_request ir where ir."chatId" = {c}.id and ir."recipientId" = {me}
                and ir.status = 'declined')
            or exists (select 1 from chat_message iw where iw."chatId" = {c}.id and iw."senderId" = {me}))"#
    ));
}

/// The key of the conversation a member has with themselves (Saved Messages).
pub fn own_key(member: &str) -> String {
    format!("{member}:{member}")
}

/// `<kind>:<id>`, the name of a conversation of any kind (`CONVERSATION_SCOPE_KEY`).
pub fn is_scope_key(key: &str) -> bool {
    key.split_once(':')
        .is_some_and(|(kind, id)| matches!(kind, "dm" | "group" | "space" | "post" | "game-thread") && is_scope_id(id))
}

pub fn is_scope_id(id: &str) -> bool {
    (1..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// A message request (`RequestFacts`): who asked whom, and what came of it.
pub struct Request {
    pub sender: String,
    pub recipient: String,
    pub status: String,
    pub decided_at: Option<At>,
}

impl Request {
    /// `requestOut`: it is `viewer`'s own, and unanswered or declined. They are not told which, and so they are never
    /// told either that it was read.
    pub fn is_out_for(&self, viewer: &str) -> bool {
        self.sender == viewer && matches!(self.status.as_str(), "pending" | "declined")
    }

    /// `hiddenFromRecipient`: it waits for `viewer`, who sees it in the Requests folder and nowhere else.
    fn is_hidden_from(&self, viewer: &str) -> bool {
        self.recipient == viewer && matches!(self.status.as_str(), "pending" | "draft")
    }
}

/// A direct conversation (`DmRow`).
pub struct Dm {
    pub id: String,
    /// Its two members in their order, the same one twice when it is Saved Messages.
    pub one: String,
    pub two: String,
    pub disappear_after: Option<i32>,
    pub theme: Option<String>,
    pub last_message_at: At,
    pub request: Option<Request>,
}

impl Dm {
    /// What `read` wants of the chat `c`.
    pub const COLUMNS: &str = r#"c.id, c."disappearAfterSec", c."themeKey", c."lastMessageAt",
        array(select dm."userId" from chat_member dm where dm."chatId" = c.id order by dm.slot),
        array(select coalesce(dm.slot, 0)::int from chat_member dm where dm."chatId" = c.id order by dm.slot),
        r."senderId", r."recipientId", r.status, r."decidedAt""#;
    pub const FROM: &str = r#"chat c left join message_request r on r."chatId" = c.id"#;
    /// How many columns that is.
    pub const WIDTH: usize = 10;

    /// `toDmRow`. None for one without members.
    pub fn read(row: &Row) -> Result<Option<Dm>, Fail> {
        let (members, slots): (Vec<String>, Vec<i32>) = (row.try_get(4)?, row.try_get(5)?);
        let in_slot = |slot: i32| members.iter().zip(&slots).find(|(_, of)| **of == slot).map(|(id, _)| id);
        let Some(one) = in_slot(1).or(members.first()) else { return Ok(None) };
        let request = match row.try_get::<_, Option<String>>(6)? {
            Some(sender) => Some(Request {
                sender,
                recipient: row.try_get(7)?,
                status: row.try_get(8)?,
                decided_at: row.try_get(9)?,
            }),
            None => None,
        };
        Ok(Some(Dm {
            id: row.try_get(0)?,
            one: one.clone(),
            two: in_slot(2).unwrap_or(one).clone(),
            disappear_after: row.try_get(1)?,
            theme: row.try_get(2)?,
            last_message_at: row.try_get(3)?,
            request,
        }))
    }

    /// `findDmFor`: the conversation, if `member` is one of the two and it does not wait for them as a request.
    pub async fn of(app: &App, id: &str, member: &str) -> Result<Option<Dm>, Fail> {
        let sql = format!("select {} from {} where c.id = $1 and c.kind = 'dm'", Dm::COLUMNS, Dm::FROM);
        let Some(row) = app.db.one("chat.dm", &sql, &[&id]).await? else { return Ok(None) };
        Ok(Dm::read(&row)?.filter(|dm| {
            (dm.one == member || dm.two == member)
                && !dm.request.as_ref().is_some_and(|request| request.is_hidden_from(member))
        }))
    }

    pub fn is_own(&self) -> bool {
        self.one == self.two
    }

    /// Whom `member` writes to in it. Themselves in Saved Messages.
    pub fn other(&self, member: &str) -> &str {
        if self.one == member { &self.two } else { &self.one }
    }

    pub fn is_out_for(&self, viewer: &str) -> bool {
        self.request.as_ref().is_some_and(|request| request.is_out_for(viewer))
    }

    /// `getPairPrivacy(…).receiptsHidden`: one of the two does not let the other see what they have read.
    pub async fn hides_receipts(&self, app: &App) -> Result<bool, Fail> {
        Ok(receipts_hidden(app, &[self]).await?.contains(&self.id))
    }
}

/// `receiptsHiddenFor`: of these conversations, those where one of the two has read receipts off, there or everywhere.
pub async fn receipts_hidden(app: &App, dms: &[&Dm]) -> Result<HashSet<String>, Fail> {
    let pairs: Vec<&Dm> = dms.iter().filter(|dm| !dm.is_own()).copied().collect();
    if pairs.is_empty() {
        return Ok(HashSet::new());
    }
    let members: Vec<String> = pairs.iter().flat_map(|dm| [dm.one.clone(), dm.two.clone()]).collect();
    let keys: Vec<String> = pairs.iter().map(|dm| format!("dm:{}", dm.id)).collect();
    let here = r#"select "scopeKey"::text from conversation_pref
        where "userId" = any($1) and "scopeKey" = any($2) and "hideReceipts""#;
    let everywhere = r#"select "userId" from user_profile where "userId" = any($1) and not "readReceipts""#;
    let (here_args, everywhere_args): ([&dyn crate::db::Arg; 2], [&dyn crate::db::Arg; 1]) =
        ([&members, &keys], [&members]);
    let (here, everywhere) = tokio::try_join!(
        app.db.all("conversationPref.hideReceipts", here, &here_args),
        app.db.all("userProfile.noReceipts", everywhere, &everywhere_args),
    )?;
    let ids = |rows: &[Row]| rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<String>, Fail>>();
    let (here, everywhere) = (ids(&here)?, ids(&everywhere)?);
    let hides = |(dm, key): &(&&Dm, &String)| {
        here.contains(*key) || everywhere.contains(&dm.one) || everywhere.contains(&dm.two)
    };
    Ok(pairs.iter().zip(&keys).filter(hides).map(|(dm, _)| dm.id.clone()).collect())
}

/// What decides whether a message of `sender` may only be a request (`GateFacts`).
struct Gate<'a> {
    sender: &'a str,
    /// `EVERYONE`, `FOLLOWERS` or `NONE` may write to the recipient.
    privacy: &'a str,
    is_followed: bool,
    takes_requests: bool,
    request: Option<&'a Request>,
}

impl Gate<'_> {
    /// `decideGate` up to what the last day and the conversation's past have to say: whether they may still ask.
    fn may_ask(&self, now: At) -> bool {
        let settled = self.request.is_some_and(|request| matches!(request.status.as_str(), "pending" | "accepted"));
        let allowed = match self.privacy {
            "EVERYONE" => true,
            "FOLLOWERS" => self.is_followed,
            _ => false,
        };
        let is_over = |request: &Request| {
            let cools = request.decided_at.is_some_and(|at| now.0 - at.0 < 30 * DAY);
            request.sender == self.sender && !(request.status == "declined" && cools)
        };
        !settled && !allowed && self.takes_requests && self.request.is_none_or(is_over)
    }
}

/// Requests one member may send in a day.
const MOST_REQUESTS: i64 = 20;

/// `requestGate(…).outcome === 'request'`: `sender` may not write to `recipient`, and may ask to.
pub async fn can_only_ask(app: &App, sender: &str, recipient: &str, request: Option<&Request>) -> Result<bool, Fail> {
    if sender == recipient {
        return Ok(false);
    }
    let sql = r#"select "dmPrivacy"::text, "dmRequests", exists (select 1 from follow
            where "followerId" = $1 and "followingId" = $2) from user_profile where "userId" = $1"#;
    let row = app.db.one("userProfile.dmPrivacy", sql, &[&recipient, &sender]).await?;
    // Without a profile everybody may write.
    let Some(row) = row else { return Ok(false) };
    let now = At::now();
    let gate = Gate {
        sender,
        privacy: row.try_get(0)?,
        takes_requests: row.try_get(1)?,
        is_followed: row.try_get(2)?,
        request,
    };
    if !gate.may_ask(now) {
        return Ok(false);
    }
    let (one, two) = if sender < recipient { (sender, recipient) } else { (recipient, sender) };
    let sql = r#"select exists (select 1 from chat_message m join chat c on c.id = m."chatId" where c."dmKey" = $1),
        (select count(*) from message_request where "senderId" = $2 and status <> 'draft' and "createdAt" >= $3)"#;
    let args = (format!("{one}:{two}"), now.plus(-DAY));
    let row = app.db.one("messageRequest.sentToday", sql, &[&args.0, &sender, &args.1]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let has_history: bool = row.try_get(0)?;
    Ok((request.is_some() || !has_history) && row.try_get::<_, i64>(1)? < MOST_REQUESTS)
}

/// `normalizeImageAlts`: a description for each picture, an empty one where there is none.
pub fn image_alts(images: usize, alts: &[String]) -> Vec<String> {
    (0..images).map(|i| alts.get(i).map(|alt| js::trim(alt).to_owned()).unwrap_or_default()).collect()
}

/// What a message is made of, as far as its line in a list cares.
#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub content: &'a str,
    pub deleted: bool,
    pub audio: Option<&'a str>,
    pub images: usize,
    pub gif: Option<&'a str>,
}

/// `conversationPreview`: the kind of the line, and its text. What was taken back or removed says nothing.
pub fn preview<'a>(message: &Body<'a>) -> (&'static str, &'a str) {
    let text = js::trim(message.content);
    let has = |address: Option<&str>| address.is_some_and(|address| !address.is_empty());
    if message.deleted {
        ("deleted", "")
    } else if has(message.audio) {
        ("voice", text)
    } else if !text.is_empty() {
        ("text", text)
    } else if message.images > 0 {
        ("image", "")
    } else if has(message.gif) {
        ("gif", "")
    } else {
        ("empty", "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_only_ask() {
        let now = At::now();
        let request = |sender: &str, status: &str, days: i64| Request {
            sender: sender.to_owned(),
            recipient: "x".to_owned(),
            status: status.to_owned(),
            decided_at: Some(now.plus(-days * DAY)),
        };
        for (privacy, is_followed, takes_requests, request, asks) in [
            ("EVERYONE", false, true, None, false),
            ("FOLLOWERS", true, true, None, false),
            ("FOLLOWERS", false, true, None, true),
            ("NONE", true, true, None, true),
            ("NONE", false, false, None, false),
            ("NONE", false, true, Some(request("me", "pending", 0)), false),
            ("NONE", false, true, Some(request("me", "accepted", 0)), false),
            ("NONE", false, true, Some(request("me", "draft", 0)), true),
            ("NONE", false, true, Some(request("them", "draft", 0)), false),
            ("NONE", false, true, Some(request("me", "declined", 29)), false),
            ("NONE", false, true, Some(request("me", "declined", 31)), true),
        ] {
            let status = request.as_ref().map(|request| request.status.clone());
            let gate = Gate { sender: "me", privacy, is_followed, takes_requests, request: request.as_ref() };
            assert_eq!(gate.may_ask(now), asks, "{privacy} {is_followed} {takes_requests} {status:?}");
        }
    }

    #[test]
    fn what_was_taken_back_says_nothing() {
        let body = Body { content: " hi ", deleted: false, audio: None, images: 1, gif: Some("g") };
        assert_eq!(preview(&body), ("text", "hi"));
        assert_eq!(preview(&Body { audio: Some("a"), ..body }), ("voice", "hi"));
        assert_eq!(preview(&Body { deleted: true, ..body }), ("deleted", ""));
        let empty = Body { content: "\u{feff} ", ..body };
        assert_eq!(preview(&empty), ("image", ""));
        assert_eq!(preview(&Body { images: 0, ..empty }), ("gif", ""));
        assert_eq!(preview(&Body { images: 0, gif: Some(""), ..empty }), ("empty", ""));
    }
}
