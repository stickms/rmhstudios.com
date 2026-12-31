//! `/api/v1/openapi.json`: the description of the developer API, which the build writes (`lib/api/openapi.ts`). Its
//! `OPTIONS` is one of `developer::preflights`.

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, header};

use crate::developer::CORS;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/v1/openapi.json", document).reads_itself()]
}

async fn document(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if ctx.build.openapi.is_empty() {
        return Err(Fail::Node);
    }
    let body = Bytes::from(ctx.build.openapi.clone());
    let mut reply = Reply { status: StatusCode::OK, headers: HeaderMap::new(), body }
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CACHE_CONTROL, "public, max-age=3600");
    for (name, value) in CORS {
        reply = reply.header(http::HeaderName::from_static(name), value);
    }
    Ok(reply)
}
