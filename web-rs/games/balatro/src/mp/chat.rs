//! Lobby and match chat (`mp/chat.ts`): rate limits on both ends, mutes and sanitising.

use super::identity::{GlyphBits, sanitize_text};
use super::ratelimit::{CHAT, Clock, KeyedBuckets, TokenBucket};
use super::wire::limits::CHAT_MAX_CHARS;

pub use super::bridge_protocol::ChatKind;

#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub from: String,
    pub name: String,
    pub text: String,
    pub kind: ChatKind,
}

pub struct Chat {
    /// In the order muted.
    pub muted: Vec<String>,
    pub enabled: bool,
    own: TokenBucket,
    incoming: KeyedBuckets,
    relay: KeyedBuckets,
}

impl Chat {
    pub fn new(now: Clock) -> Self {
        Self {
            muted: Vec::new(),
            enabled: true,
            own: TokenBucket::new(CHAT, now.clone()),
            incoming: KeyedBuckets::new(CHAT, now.clone()),
            relay: KeyedBuckets::new(CHAT, now),
        }
    }

    /// Own line: the text to send, or None when empty or over the sender limit.
    pub fn prepare_own(&mut self, text: &str) -> Option<String> {
        let clean = sanitize_text(text, GlyphBits::All, CHAT_MAX_CHARS);
        if clean.is_empty() || !self.own.take(1.0) {
            return None;
        }
        Some(clean)
    }

    /// Host: may this sender's line be relayed?
    pub fn allow_relay(&mut self, from: &str) -> bool {
        self.relay.take(from, 1.0)
    }

    /// A received line as what to show, or None (muted, disabled, flooding, empty).
    #[allow(clippy::too_many_arguments)]
    pub fn receive(
        &mut self,
        from: &str,
        name: &str,
        text: &str,
        system: bool,
        self_id: Option<&str>,
        bits: Option<&[u8]>,
    ) -> Option<ChatLine> {
        if !system
            && (Some(from) == self_id || !self.enabled || self.is_muted(from) || !self.incoming.take(from, 1.0))
        {
            return None;
        }
        let clean = sanitize_text(text, bits.into(), CHAT_MAX_CHARS);
        if clean.is_empty() {
            return None;
        }
        let kind = if system { ChatKind::System } else { ChatKind::In };
        Some(ChatLine { from: from.to_owned(), name: name.to_owned(), text: clean, kind })
    }

    /// The line shown for our own message.
    pub fn own_line(self_id: &str, name: &str, text: &str, bits: Option<&[u8]>) -> ChatLine {
        ChatLine {
            from: self_id.to_owned(),
            name: name.to_owned(),
            text: sanitize_text(text, bits.into(), CHAT_MAX_CHARS),
            kind: ChatKind::Own,
        }
    }

    pub fn is_muted(&self, id: &str) -> bool {
        self.muted.iter().any(|m| m == id)
    }

    pub fn mute(&mut self, id: &str, on: bool) {
        if !on {
            self.muted.retain(|m| m != id);
        } else if !self.is_muted(id) {
            self.muted.push(id.to_owned());
        }
    }
}
