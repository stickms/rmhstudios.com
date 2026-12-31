//! /rmh-internal-affairs and its three pages: whole documents of `lib/internal-affairs/`, sent byte for byte with what
//! Node sends them with (`app/routes/rmh-internal-affairs*.ts`, `server/nitro/security-headers.ts`, and the report-only
//! policy with a nonce that `app/router.tsx` sets on every route). No script of theirs carries the nonce, there or here.

use std::io::Read;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use site_ui::address::Address;

use crate::bridge::Csp;
use crate::document::PERSONAL;
use crate::visitor::Visitor;

const LANDING: &str = include_str!("../../../../lib/internal-affairs/landing.html");
const DEPARTMENT: &str = include_str!("../../../../lib/internal-affairs/department.html");
const SUCCESS: &str = include_str!("../../../../lib/internal-affairs/success.html");
const APPEAL: &str = include_str!("../../../../lib/internal-affairs/appeal.html");

pub struct Served {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: &'static str,
}

/// None when the address is not one of these.
pub fn answer(path: &str, visitor: &Visitor<'_>, csp: &Csp, https: bool) -> Option<Served> {
    let page = if path == "/rmh-internal-affairs" {
        Some(LANDING)
    } else {
        let address = Address::matched("/rmh-internal-affairs/:page", path, None)?;
        match address.param("page") {
            "department" => Some(DEPARTMENT),
            "success" => Some(SUCCESS),
            "appeal" => Some(APPEAL),
            _ => None,
        }
    };
    // A reader of their own gets no copy of it kept for others (`server/nitro/anon-html-cache.ts`).
    let own = visitor.session || visitor.data_saver;
    let (status, kind, cache) = match page {
        Some(_) => (
            StatusCode::OK,
            "text/html; charset=utf-8",
            Some(if own { PERSONAL } else { "public, max-age=3600, stale-while-revalidate=86400" }),
        ),
        None => (StatusCode::NOT_FOUND, "text/plain; charset=utf-8", visitor.session.then_some("private, no-store")),
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    if let Some(cache) = cache {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("x-permitted-cross-domain-policies", "none"),
        ("content-security-policy", &csp.enforced),
        ("content-security-policy-report-only", &with_nonce(&csp.bare, nonce().as_deref())),
        ("reporting-endpoints", &csp.reporting_endpoints),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(HeaderName::from_static(name), value);
        }
    }
    if https {
        let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
        headers.insert(header::STRICT_TRANSPORT_SECURITY, year);
    }
    Some(Served { status, headers, body: page.unwrap_or("Not found") })
}

/// 128 random bits (`generateNonce` in `lib/csp/nonce.server.ts`).
fn nonce() -> Option<String> {
    let mut bytes = [0; 16];
    std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut bytes).ok()?;
    Some(BASE64_STANDARD.encode(bytes))
}

/// `buildScriptSrc`: the nonce comes right after `'self'`.
fn with_nonce(policy: &str, nonce: Option<&str>) -> String {
    let Some(nonce) = nonce else { return policy.to_owned() };
    let with = ["script-src 'self' 'nonce-", nonce, "' 'strict-dynamic'"].concat();
    policy.replacen("script-src 'self'", &with, 1)
}
