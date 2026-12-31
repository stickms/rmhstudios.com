//! Web push (`lib/push/send.server.ts`): the payload sealed for the one device (RFC 8291, `aes128gcm`), signed with the
//! site's VAPID key (RFC 8292), posted to the browser's push service. It never fails what it tells of.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use http::Request;
use http_body_util::Full;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use ring::{aead, agreement, hmac};
use serde::Serialize;

use crate::App;
use crate::db::Db;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::notify::{Payload, Type};

const PATIENCE: Duration = Duration::from_secs(15);

/// The site's key pair, or None where push is not set up.
pub struct Vapid {
    public: String,
    subject: String,
    key: EcdsaKeyPair,
}

impl Vapid {
    pub fn new(public: &str, private: &str, subject: &str) -> Option<Vapid> {
        let decode = |text: &str| URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')).ok();
        let key = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &decode(private)?,
            &decode(public)?,
            &SystemRandom::new(),
        )
        .ok()?;
        Some(Vapid { public: public.to_owned(), subject: subject.to_owned(), key })
    }

    /// `Authorization: vapid t=…, k=…` for the push service at `audience`, good for twelve hours.
    pub fn authorization(&self, audience: &str, now: At) -> Result<String, Fail> {
        #[derive(Serialize)]
        struct Claims<'a> {
            aud: &'a str,
            exp: i64,
            sub: &'a str,
        }
        let claims = Claims { aud: audience, exp: now.0 / 1000 + 12 * 60 * 60, sub: &self.subject };
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(r#"{"typ":"JWT","alg":"ES256"}"#),
            URL_SAFE_NO_PAD.encode(js::stringify(&claims)?)
        );
        let signature = self
            .key
            .sign(&SystemRandom::new(), signed.as_bytes())
            .map_err(|_| Fail::broke("the VAPID signature failed"))?;
        Ok(format!("vapid t={signed}.{}, k={}", URL_SAFE_NO_PAD.encode(signature.as_ref()), self.public))
    }
}

static CONFIGURED: LazyLock<Option<Vapid>> = LazyLock::new(|| {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (public, private) = (set("VAPID_PUBLIC_KEY")?, set("VAPID_PRIVATE_KEY")?);
    let subject = set("VAPID_SUBJECT").unwrap_or_else(|| "mailto:admin@rmhstudios.com".to_owned());
    let vapid = Vapid::new(&public, &private, &subject);
    if vapid.is_none() {
        eprintln!("[api] push: invalid VAPID configuration");
    }
    vapid
});

fn mac(key: &[u8], parts: &[&[u8]]) -> hmac::Tag {
    let mut context = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
    for part in parts {
        context.update(part);
    }
    context.sign()
}

/// The body of a push: `payload` sealed for the device with the public key `p256dh` and the secret `auth`, both
/// base64url as the browser gives them.
pub fn seal(p256dh: &str, auth: &str, payload: &[u8]) -> Result<Vec<u8>, Fail> {
    let no = |what: &str| Fail::broke(format_args!("push subscription: {what}"));
    let decode = |text: &str| URL_SAFE_NO_PAD.decode(text.trim_end_matches('=').replace('+', "-").replace('/', "_"));
    let device = decode(p256dh).ok().filter(|key| key.len() == 65).ok_or_else(|| no("p256dh"))?;
    let auth = decode(auth).ok().filter(|key| key.len() >= 16).ok_or_else(|| no("auth"))?;

    let random = SystemRandom::new();
    let own = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &random).map_err(|_| no("no key"))?;
    let public = own.compute_public_key().map_err(|_| no("no key"))?;
    let mut salt = [0; 16];
    random.fill(&mut salt).map_err(|_| no("no randomness"))?;

    let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &device);
    let secret = agreement::agree_ephemeral(own, &peer, |shared| {
        let first = mac(&auth, &[shared]);
        mac(first.as_ref(), &[b"WebPush: info\0", &device, public.as_ref(), &[1]])
    })
    .map_err(|_| no("p256dh"))?;
    let extracted = mac(&salt, &[secret.as_ref()]);
    let key = mac(extracted.as_ref(), &[b"Content-Encoding: aes128gcm\0\x01"]);
    let nonce = mac(extracted.as_ref(), &[b"Content-Encoding: nonce\0\x01"]);

    let key = aead::UnboundKey::new(&aead::AES_128_GCM, &key.as_ref()[..16]).map_err(|_| no("no key"))?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&nonce.as_ref()[..12]).map_err(|_| no("no nonce"))?;
    // One record, which is the last: the delimiter is 2.
    let mut sealed = payload.to_vec();
    sealed.push(2);
    aead::LessSafeKey::new(key)
        .seal_in_place_append_tag(nonce, aead::Aad::empty(), &mut sealed)
        .map_err(|_| no("not sealed"))?;

    let record = u32::try_from(sealed.len()).map_err(|_| no("too long"))?.max(4096);
    let mut body = salt.to_vec();
    body.extend_from_slice(&record.to_be_bytes());
    body.push(65);
    body.extend_from_slice(public.as_ref());
    body.extend_from_slice(&sealed);
    Ok(body)
}

/// Only the browsers' own push services are sent to (`lib/push/push-endpoint.ts`): an endpoint is whatever a member's
/// client posted.
pub fn allowed(endpoint: &str) -> bool {
    // A fake push service on this machine, in a debug build alone.
    #[cfg(debug_assertions)]
    if endpoint.starts_with("http://127.0.0.1:") && std::env::var_os("WEB_RS_PUSH_FAKE").is_some() {
        return true;
    }
    let Ok(url) = url::Url::parse(endpoint) else { return false };
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    matches!(host.as_str(), "fcm.googleapis.com" | "updates.push.services.mozilla.com" | "web.push.apple.com")
        || [".push.services.mozilla.com", ".notify.windows.com", ".push.apple.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

#[derive(Serialize)]
struct Action {
    action: &'static str,
    title: &'static str,
}

#[derive(Serialize)]
struct Sent<'a> {
    #[serde(flatten)]
    payload: &'a Payload<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nid: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    actions: Option<Vec<Action>>,
}

/// The buttons a notification offers (`pushActionsFor`).
fn actions(kind: Type, entity_type: Option<&str>) -> Vec<Action> {
    let mut actions = Vec::new();
    if kind == Type::Mention && entity_type == Some("rmhark") {
        actions.push(Action { action: "like", title: "Like" });
    }
    if kind == Type::Follow && entity_type == Some("user") {
        actions.push(Action { action: "follow-back", title: "Follow back" });
    }
    actions.push(Action { action: "mark-read", title: "Mark as read" });
    actions
}

async fn post(vapid: &Vapid, endpoint: &str, p256dh: &str, auth: &str, message: &[u8]) -> Result<u16, Fail> {
    let url = url::Url::parse(endpoint).map_err(Fail::broke)?;
    let audience = url.origin().ascii_serialization();
    let body = seal(p256dh, auth, message)?;
    let request = Request::post(endpoint)
        .header("ttl", "86400")
        .header("content-length", body.len())
        .header("content-type", "application/octet-stream")
        .header("content-encoding", "aes128gcm")
        .header("authorization", vapid.authorization(&audience, At::now())?)
        .header("urgency", "normal")
        .body(Full::new(Bytes::from(body)))
        .map_err(Fail::broke)?;
    Ok(crate::outbound::send(request, PATIENCE).await?.status().as_u16())
}

/// Sends `message` to every subscription of `user`, and forgets those the push service says are gone.
async fn send(db: &Db, user: &str, message: &[u8]) -> Result<(), Fail> {
    let Some(vapid) = &*CONFIGURED else { return Ok(()) };
    let rows = db
        .all(
            "pushSubscription.byUser",
            r#"select id, endpoint, p256dh, auth from push_subscription where "userId" = $1"#,
            &[&user],
        )
        .await?;
    let sends = rows.iter().map(|row| async move {
        let (id, endpoint): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (p256dh, auth): (String, String) = (row.try_get(2)?, row.try_get(3)?);
        if !allowed(&endpoint) {
            return Ok(());
        }
        match post(vapid, &endpoint, &p256dh, &auth, message).await {
            Ok(404 | 410) => {
                let gone = "delete from push_subscription where id = $1";
                if let Err(error) = db.all("pushSubscription.delete", gone, &[&id]).await {
                    eprintln!("[api] push: not forgotten: {error:?}");
                }
            }
            Ok(200..=299) => {}
            Ok(status) => eprintln!("[api] push: send failed: {status}"),
            Err(error) => eprintln!("[api] push: send failed: {error:?}"),
        }
        Ok::<_, Fail>(())
    });
    futures_util::future::join_all(sends).await.into_iter().collect()
}

/// `sendPushToUser`, without being waited for. `row` is the notification it mirrors, for the buttons to act on.
pub fn mirror(app: &Arc<App>, user: &str, payload: &Payload<'_>, row: Option<(&str, Type, Option<&str>)>) {
    if CONFIGURED.is_none() {
        return;
    }
    let sent = Sent {
        payload,
        nid: row.map(|(id, _, _)| id),
        actions: row.map(|(_, kind, entity_type)| actions(kind, entity_type)),
    };
    let Ok(message) = js::stringify(&sent) else { return };
    let (app, user) = (app.clone(), user.to_owned());
    crate::beside(async move {
        if let Err(error) = send(&app.db, &user, &message).await {
            eprintln!("[api] push: {error:?}");
        }
    });
}

/// `sendPushToUser`, waited for, for a job: the payload alone, with no row's buttons.
pub async fn to_user(db: &Db, user: &str, payload: &Payload<'_>) {
    if CONFIGURED.is_none() {
        return;
    }
    let Ok(message) = js::stringify(&Sent { payload, nid: None, actions: None }) else { return };
    if let Err(error) = send(db, user, &message).await {
        eprintln!("[api] push: {error:?}");
    }
}
