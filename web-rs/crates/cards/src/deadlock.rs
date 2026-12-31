use std::sync::Arc;

use bytes::Bytes;
use site_api::endpoint::Ctx;

use crate::{Env, Undrawn};

pub async fn page_card(env: &Arc<Env>, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let _ = (env, title, subtitle);
    Err(Undrawn::Failed("not written yet".into()))
}

pub async fn stack(env: &Arc<Env>, ctx: &Ctx, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let _ = (env, ctx, title, subtitle);
    Err(Undrawn::Failed("not written yet".into()))
}
