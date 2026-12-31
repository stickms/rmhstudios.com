//! Sound channels and the engine's rules for them (audio/channels.ts), plus the mixer's volume groups.
//!
//! CHAN_STATIC, CHAN_STREAM and looping sounds take a static channel: they never replace and are never replaced. A
//! dynamic sound on any channel but CHAN_AUTO replaces what its entity plays on that channel; CHAN_REPLACE matches all.

pub use source_sim::events::{CHAN_AUTO, CHAN_BODY, CHAN_ITEM, CHAN_STATIC, CHAN_VOICE, CHAN_WEAPON};

pub const CHAN_REPLACE: i32 = -1;
pub const CHAN_STREAM: i32 = 5;
pub const CHAN_VOICE2: i32 = 7;
pub const CHAN_VOICE_BASE: i32 = 8;
pub const CHAN_USER_BASE: i32 = CHAN_VOICE_BASE + 128;

/// The groups the user sets a level for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeGroup {
    Master,
    Sfx,
    Voice,
    Music,
    Ui,
}

pub const VOLUME_GROUPS: [VolumeGroup; 5] =
    [VolumeGroup::Master, VolumeGroup::Sfx, VolumeGroup::Voice, VolumeGroup::Music, VolumeGroup::Ui];

/// The groups a sound can play in (master scales them all).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoundGroup {
    #[default]
    Sfx,
    Voice,
    Music,
    Ui,
}

impl From<SoundGroup> for VolumeGroup {
    fn from(g: SoundGroup) -> Self {
        match g {
            SoundGroup::Sfx => VolumeGroup::Sfx,
            SoundGroup::Voice => VolumeGroup::Voice,
            SoundGroup::Music => VolumeGroup::Music,
            SoundGroup::Ui => VolumeGroup::Ui,
        }
    }
}

/// What the replacement rules need to know about a playing sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelSlot {
    /// Entity the sound belongs to; `None` for a sound from a bare position (never replaced).
    pub entity: Option<i32>,
    pub channel: i32,
    /// Looping sounds always hold a static channel.
    pub looping: bool,
}

/// Whether a sound on this channel takes a static channel.
pub fn is_static_channel(channel: i32, looping: bool) -> bool {
    looping || channel == CHAN_STATIC || channel == CHAN_STREAM
}

/// Whether starting `incoming` stops the playing sound `existing` (SND_PickDynamicChannel).
pub fn replaces_on_channel(existing: ChannelSlot, incoming: ChannelSlot) -> bool {
    if incoming.entity.is_none() || existing.entity != incoming.entity {
        return false;
    }
    if incoming.channel == CHAN_AUTO {
        return false;
    }
    if is_static_channel(incoming.channel, incoming.looping) || is_static_channel(existing.channel, existing.looping) {
        return false;
    }
    incoming.channel == CHAN_REPLACE || existing.channel == incoming.channel
}

/// Whether a stop request (entity, channel) matches a playing sound (S_StopSound).
pub fn stop_matches(slot: ChannelSlot, entity: i32, channel: i32) -> bool {
    if slot.entity != Some(entity) {
        return false;
    }
    channel == CHAN_REPLACE || channel == CHAN_AUTO || slot.channel == channel
}

pub fn is_voice_channel(channel: i32) -> bool {
    channel == CHAN_VOICE || channel == CHAN_VOICE2
}

/// The volume group of a sound: music by its folder, voice by channel or folder, UI by folder, else effects.
pub fn sound_group_of(channel: i32, path: Option<&str>) -> SoundGroup {
    let p = path.unwrap_or("");
    if p.starts_with("sound/music/") {
        SoundGroup::Music
    } else if is_voice_channel(channel) || p.starts_with("sound/vo/") || p.contains("/vo/") {
        SoundGroup::Voice
    } else if p.starts_with("sound/ui/") {
        SoundGroup::Ui
    } else {
        SoundGroup::Sfx
    }
}
