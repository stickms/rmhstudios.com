//! What sign-in sends out: mail and notices. **The one place** that knows how, so that the batches that own them
//! (`api-notify`, `api-files`) can put theirs here.
//!
//! Until then nothing leaves: a mail is logged, as `lib/email/send.server.ts` does without `RESEND_API_KEY`, and a
//! notice is logged too. So a server with `RESEND_API_KEY` set does not take any path of `/api/auth` that sends
//! (`auth::Route::sends`), and a path that notifies stays Node's until notices are written.

use crate::App;

pub struct Email<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: &'a str,
}

/// `sendEmail`. An address that a provider without e-mail stands in gets none.
pub async fn send_email(_app: &App, email: Email<'_>) -> bool {
    if is_placeholder(email.to) {
        return false;
    }
    eprintln!("[email] (not sent by Rust) subject={:?}", email.subject);
    true
}

/// `isPlaceholderEmail`.
pub fn is_placeholder(email: &str) -> bool {
    crate::js::trim(email).to_lowercase().ends_with(".placeholder.invalid")
}

/// A change to how an account is protected (`lib/auth/security-notice.server.ts`, `SignInChange`).
#[derive(Debug)]
pub enum Change {
    Connected(String),
    Removed(String),
    Merged(Vec<String>),
    PasskeyAdded,
    PasskeyRemoved,
    PasswordChanged,
    TwoFactorEnabled,
    TwoFactorDisabled,
    BackupCodesRegenerated,
}

/// `notifySignInChange`: in the app at once and by mail.
pub async fn sign_in_changed(_app: &App, _user_id: &str, change: Change) {
    eprintln!("[auth] notice not sent by Rust: {change:?}");
}

/// The warning of a sign-in from a device the account has not used (`lib/auth/session-alert.server.ts`).
pub async fn new_device(_app: &App, _user_id: &str, _session_id: &str, device: &str) {
    eprintln!("[auth] new-device alert not sent by Rust: {device}");
}
