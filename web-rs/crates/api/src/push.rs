//! Web push (`lib/push/send.server.ts`). Not sending yet.

use crate::App;
use crate::notify::{Payload, Type};

/// To every subscription of `user`. `row` is the notification it mirrors, for the buttons to act on.
pub async fn send(_app: &App, _user: &str, _payload: &Payload<'_>, _row: Option<(&str, Type, Option<&str>)>) {}
