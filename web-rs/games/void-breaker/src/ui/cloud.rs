//! The Forge's progression, on this device and on the account (`engine/cloud.ts`, `lib/game-saves/`). The run in
//! progress stays on the device.

use kit::json::Raw;
use kit::{Answer, Cx, Start};
use serde::{Deserialize, Serialize};

use super::Msg;
use crate::engine::meta::Meta;
use crate::engine::save::{META_KEY, META_OWNER_KEY, dominates, meta_file, read_meta};

const URL: &str = "/api/game-saves/void-breaker";

/// What is written beside a save, about the save.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Owner {
    pub owner: Option<String>,
    pub at: f64,
}

pub enum Cloud {
    /// The account has not answered: the cores this device has are not shown, nor written over.
    Loading {
        local: Option<Meta>,
        earned: f64,
    },
    /// Two saves, neither containing the other: the player picks. Nothing is written until then.
    Conflict {
        local: Meta,
        cloud: Meta,
    },
    Ready,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answered {
    save_data: Option<Raw>,
}

/// The local copy, if it is this player's.
fn local(start: &Start, identity: Option<&str>) -> Option<Meta> {
    let owner = start.read_json::<Owner>(META_OWNER_KEY).unwrap_or_default();
    if let (Some(had), Some(me)) = (owner.owner.as_deref(), identity)
        && had != me
    {
        return None;
    }
    start.read(META_KEY).and_then(|raw| read_meta(&raw))
}

pub struct Forge {
    /// The member, or None for a guest: then nothing is sent.
    pub identity: Option<String>,
    pub meta: Meta,
    pub cloud: Cloud,
}

impl Forge {
    pub fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let identity = start.user.as_ref().map(|user| user.id.clone());
        let own = local(start, identity.as_deref());
        let (meta, cloud) = if identity.is_some() {
            cx.get(URL, Msg::Cloud);
            (Meta::default(), Cloud::Loading { local: own, earned: 0.0 })
        } else {
            (own.unwrap_or_default(), Cloud::Ready)
        };
        Self { identity, meta, cloud }
    }

    pub fn ready(&self) -> bool {
        matches!(self.cloud, Cloud::Ready)
    }

    fn write_local(&self, cx: &mut Cx<Msg>) {
        cx.store_json(META_KEY, &meta_file(&self.meta));
        cx.store_json(META_OWNER_KEY, &Owner { owner: self.identity.clone(), at: cx.clock });
    }

    fn write_cloud(&self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<T: Serialize> {
            save_data: T,
        }
        if self.identity.is_some() {
            cx.tell("POST", URL, Some(&Body { save_data: meta_file(&self.meta) }));
        }
    }

    /// Writes the progression everywhere it belongs.
    pub fn persist(&self, cx: &mut Cx<Msg>) {
        self.write_local(cx);
        self.write_cloud(cx);
    }

    /// Cores a run has earned.
    pub fn earn(&mut self, cores: f64, cx: &mut Cx<Msg>) {
        match &mut self.cloud {
            Cloud::Loading { earned, .. } => *earned += cores,
            // The run could not have begun over the dialog.
            Cloud::Conflict { local, cloud, .. } => {
                local.cores += cores;
                cloud.cores += cores;
            }
            Cloud::Ready => {
                self.meta.cores += cores;
                self.persist(cx);
            }
        }
    }

    /// The account's answer: `resolve` of `cloud-save.ts`.
    pub fn answered(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let Cloud::Loading { local, earned } = &mut self.cloud else { return };
        let (local, earned) = (local.take(), *earned);
        let cloud = answer.found::<Answered>().and_then(|a| a.save_data).and_then(|raw| read_meta(&raw.0));
        let (meta, push) = match (local, cloud) {
            (None, None) => (Meta::default(), false),
            (None, Some(cloud)) => (cloud, false),
            (Some(local), None) => (local, true),
            (Some(local), Some(cloud)) => match (dominates(&local, &cloud), dominates(&cloud, &local)) {
                // Ahead, or the same save seen twice: this device's, and the account is brought up to it.
                (true, _) => (local, true),
                (false, true) => (cloud, false),
                (false, false) => {
                    let mut cloud = cloud;
                    let mut local = local;
                    local.cores += earned;
                    cloud.cores += earned;
                    self.cloud = Cloud::Conflict { local, cloud };
                    return;
                }
            },
        };
        self.meta = meta;
        self.cloud = Cloud::Ready;
        if earned > 0.0 {
            self.meta.cores += earned;
            self.persist(cx);
        } else if push {
            self.write_cloud(cx);
        }
    }

    /// The player has picked: written to both sides at once.
    pub fn choose(&mut self, keep_local: bool, cx: &mut Cx<Msg>) {
        let Cloud::Conflict { local, cloud, .. } = &self.cloud else { return };
        self.meta = if keep_local { local.clone() } else { cloud.clone() };
        self.cloud = Cloud::Ready;
        self.persist(cx);
    }
}
