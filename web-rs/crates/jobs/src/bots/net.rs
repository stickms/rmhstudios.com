//! Asking other sites (`safeFetch`): only public addresses, by https, with a limit on what is read. A test names a fake
//! on this machine in `RMH_FAKE_WEB`, which is then asked for `<host>/<path>`.

use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request};
use http_body_util::Full;
use site_api::{llm, outbound, safe_fetch};

/// The status and the body of an answer. None when it could not be had or is longer than `most`.
pub async fn ask(
    url: &str,
    method: Method,
    headers: &[(&'static str, &str)],
    body: Bytes,
    patience: Duration,
    most: usize,
) -> Option<(u16, Bytes)> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        map.insert(HeaderName::from_static(name), HeaderValue::from_str(value).ok()?);
    }
    if let Some(fake) = llm::fake("RMH_FAKE_WEB") {
        let rest = url.strip_prefix("https://")?;
        let mut request = Request::builder().method(method).uri(format!("{fake}/{rest}"));
        *request.headers_mut()? = map;
        let response = outbound::send(request.body(Full::new(body)).ok()?, patience).await.ok()?;
        let status = response.status().as_u16();
        return Some((status, outbound::read(response.into_body(), most, patience).await.ok()?));
    }
    let options = safe_fetch::Options { method, headers: map, body, timeout: patience, ..Default::default() };
    let answer = safe_fetch::fetch(url, options).await.ok()?;
    let status = answer.status.as_u16();
    Some((status, answer.bytes(most).await.ok()??))
}

pub async fn get(url: &str, headers: &[(&'static str, &str)], patience: Duration, most: usize) -> Option<Bytes> {
    let (status, body) = ask(url, Method::GET, headers, Bytes::new(), patience, most).await?;
    (200..300).contains(&status).then_some(body)
}
