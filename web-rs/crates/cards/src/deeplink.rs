use std::sync::Arc;

use bytes::Bytes;

use crate::{Env, Undrawn};

pub async fn card(env: &Arc<Env>, eyebrow: &str, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let _ = (env, eyebrow, title, subtitle);
    Err(Undrawn::Failed("not written yet".into()))
}
