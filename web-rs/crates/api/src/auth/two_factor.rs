//! Two-step verification (`plugins/two-factor`). Not written yet: a password sign-in of a member who has it is
//! refused, so that a password alone never opens such an account.

use super::Route;
use super::wire::{Cx, Stop};
use crate::reply::Reply;
use crate::session::{Session, User};

pub fn routes() -> Vec<Route> {
    Vec::new()
}

/// The plugin's hook behind `/sign-in/email`: None when the password is enough.
pub async fn after_password(cx: &mut Cx, user: &User, session: &Session) -> Result<Option<Reply>, Stop> {
    if user.two_factor_enabled != Some(true) {
        return Ok(None);
    }
    super::session::delete(&cx.app, &session.token).await?;
    super::session::delete_cookies(cx);
    Err(Stop::Broke(crate::fail::Fail::broke("two steps are Node's")))
}
