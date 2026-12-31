use std::sync::Arc;

use bytes::Bytes;

use crate::{Env, Undrawn};

pub async fn section(env: &Arc<Env>, kind: &str, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let _ = (env, kind, title, subtitle);
    Err(Undrawn::Failed("not written yet".into()))
}
