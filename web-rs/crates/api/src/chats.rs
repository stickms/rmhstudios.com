//! What direct messages and group chats have in common (`lib/chat/chat.server.ts`, `lib/messages/message-view.ts`).
//!
//! A direct conversation and a group are rows of one table and their ids look alike, so **every lookup names the
//! kind**. Whoever reads a chat goes through here.

use crate::db::Sql;
use crate::js;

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
