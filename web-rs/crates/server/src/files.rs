//! The build's static files (`.output/public`), sent as Nitro sends them: its cache rules (`vite.config.ts`) and the
//! headers `server/nitro/security-headers.ts` adds. Off unless `WEB_RS_FILES=1`. Whatever is not plainly a file here
//! is the app's to answer: a range, a name it does not have, a type it does not know, a path that is odd.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Response, StatusCode, header};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::bridge::Bridge;

/// Read whole into memory, so a larger one is left to the app, which streams it.
const LARGEST: u64 = 4 * 1024 * 1024;

const FOREVER: &str = "public, max-age=31536000, immutable";
const MONTH: &str = "public, max-age=2592000";

pub struct Files {
    folder: PathBuf,
    security: HeaderMap,
}

impl Files {
    pub fn new(folder: &Path, bridge: &Bridge) -> Result<Self, String> {
        let folder = folder.canonicalize().map_err(|why| format!("{}: {why}", folder.display()))?;
        // A file has none of a document's inline scripts, so its policy does not name the two the bridge adds.
        let mut report = bridge.csp.report_only.clone();
        for script in [&bridge.speculation_rules, &bridge.css_cookie.script] {
            let hash = format!(" 'sha256-{}'", STANDARD.encode(Sha256::digest(script.as_bytes())));
            report = report.replacen(&hash, "", 1);
        }
        let mut security = HeaderMap::new();
        for (name, value) in [
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "strict-origin-when-cross-origin"),
            ("x-permitted-cross-domain-policies", "none"),
            ("content-security-policy", &bridge.csp.enforced),
            ("content-security-policy-report-only", &report),
            ("reporting-endpoints", &bridge.csp.reporting_endpoints),
        ] {
            let value = HeaderValue::from_str(value).map_err(|why| format!("{name}: {why}"))?;
            security.insert(HeaderName::from_static(name), value);
        }
        Ok(Self { folder, security })
    }

    /// The answer, if it is one to give from here.
    pub fn answer(&self, method: &Method, path: &str, request: &HeaderMap, https: bool) -> Option<Response<Bytes>> {
        let asks = [header::RANGE, header::IF_MATCH, header::IF_UNMODIFIED_SINCE];
        if !matches!(*method, Method::GET | Method::HEAD) || asks.iter().any(|name| request.contains_key(name)) {
            return None;
        }
        // Without a tag to compare, the date is the app's to read.
        if request.contains_key(header::IF_MODIFIED_SINCE) && !request.contains_key(header::IF_NONE_MATCH) {
            return None;
        }
        let kind = kind(path)?;
        if !plain(path) {
            return None;
        }
        let (mut file, mut about) = self.file(&path[1..])?;
        let other = |ending: &str| self.folder.join(format!("{}{ending}", &path[1..])).exists();
        if other(".br") || other(".zst") {
            return None;
        }
        let packed = other(".gz");
        let gzip = packed && accepts_gzip(request)?;
        if gzip {
            (file, about) = self.file(&format!("{}.gz", &path[1..]))?;
        }
        if about.len() > LARGEST {
            return None;
        }
        let modified = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let tag = format!("\"{:x}-{:x}{}\"", about.len(), modified.as_nanos(), if gzip { "-gz" } else { "" });
        let fresh = request.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|given| {
            given.split(',').map(str::trim).any(|one| one == "*" || one.strip_prefix("W/").unwrap_or(one) == tag)
        });

        let mut response = Response::new(Bytes::new());
        let headers = response.headers_mut();
        headers.clone_from(&self.security);
        headers.insert(header::ETAG, HeaderValue::from_str(&tag).ok()?);
        headers.insert(header::LAST_MODIFIED, HeaderValue::from_str(&date(modified.as_secs())?).ok()?);
        let session = request.get_all(header::COOKIE).iter().any(|value| {
            let value = String::from_utf8_lossy(value.as_bytes());
            value.contains("session_token") || value.contains("session_data")
        });
        // A signed-in reader's file with no rule of its own: `privateFallbackCacheControl`.
        if let Some(cache) = cache_control(path).or(session.then_some("private, no-cache")) {
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        }
        if packed {
            headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        }
        if https {
            let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
            headers.insert(header::STRICT_TRANSPORT_SECURITY, year);
        }
        if fresh {
            *response.status_mut() = StatusCode::NOT_MODIFIED;
            return Some(response);
        }
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
        headers.insert(header::CONTENT_LENGTH, about.len().into());
        if gzip {
            headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        } else if about.len() > 0 {
            headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        }
        if *method == Method::GET {
            *response.body_mut() = std::fs::read(file).ok()?.into();
        }
        Some(response)
    }

    /// A file of the folder, never one a link leads out of it to.
    fn file(&self, name: &str) -> Option<(PathBuf, Metadata)> {
        let path = self.folder.join(name).canonicalize().ok()?;
        let about = path.metadata().ok()?;
        (path.starts_with(&self.folder) && about.is_file()).then_some((path, about))
    }
}

/// Letters, digits and a few marks between single slashes, and no part that starts with a dot. Not what is encoded,
/// nor what has a policy or a handler of its own in the app.
fn plain(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else { return false };
    let part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~@+".contains(&b))
    };
    let apps = ["api/", "_serverFn/", "blog/", "news/", "rmh-research/reports/"];
    rest.split('/').all(part) && !apps.iter().any(|start| rest.starts_with(start))
}

/// Nitro's type for a file's ending. No page (`html` has its own cache rules) and no packed variant.
fn kind(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1 {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "glb" => "model/gltf-binary",
        _ => return None,
    })
}

fn cache_control(path: &str) -> Option<&'static str> {
    let under = |starts: &[&str]| starts.iter().any(|start| path.starts_with(start));
    if under(&["/assets/", "/islands/", "/images/_variants/"]) {
        Some(FOREVER)
    } else {
        under(&["/images/", "/music/", "/sprites/"]).then_some(MONTH)
    }
}

/// None for a reader who weighs the encodings: which one they get is the app's to work out.
fn accepts_gzip(request: &HeaderMap) -> Option<bool> {
    let accept = request.get(header::ACCEPT_ENCODING).map_or(Ok(""), |v| v.to_str()).ok()?;
    if accept.contains("q=") && !accept.split(',').all(|one| !one.contains("q=") || one.trim().ends_with("q=1.0")) {
        return None;
    }
    let named = |one: &str| matches!(one.split(';').next().map(str::trim), Some("gzip" | "*"));
    Some(accept.split(',').any(named))
}

/// `Thu, 01 Jan 1970 00:00:00 GMT`.
fn date(seconds: u64) -> Option<String> {
    let at = OffsetDateTime::from_unix_timestamp(seconds.try_into().ok()?).ok()?;
    let (day, month) = (at.weekday().to_string(), at.month().to_string());
    Some(format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        day.get(..3)?,
        at.day(),
        month.get(..3)?,
        at.year(),
        at.hour(),
        at.minute(),
        at.second()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_file_is_sent_and_nothing_outside_the_folder() {
        let root = std::env::temp_dir().join(format!("rmh-web-files-{}", std::process::id()));
        let folder = root.join("public");
        for (name, text) in [
            ("public/assets/a.js", "js"),
            ("public/images/a.svg", "svg"),
            ("public/images/a.svg.gz", "gz"),
            ("public/favicon.svg", "icon"),
            ("public/.env.txt", "hidden"),
            ("public/page.html", "page"),
            ("secret.txt", "secret"),
        ] {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::os::unix::fs::symlink(root.join("secret.txt"), folder.join("link.txt")).unwrap();
        let files = Files::new(&folder, crate::bridge::for_tests()).unwrap();

        let ask = |method: Method, path: &str, sent: &[(HeaderName, &str)]| {
            let sent = sent.iter().map(|(name, value)| (name.clone(), HeaderValue::from_str(value).unwrap()));
            files.answer(&method, path, &sent.collect(), true)
        };
        let get = |path: &str| ask(Method::GET, path, &[]);
        let of =
            |answer: &Response<Bytes>, name: &str| answer.headers().get(name).map(|v| v.to_str().unwrap().to_owned());

        let js = get("/assets/a.js").unwrap();
        assert_eq!(js.body().as_ref(), b"js");
        assert_eq!(of(&js, "cache-control").as_deref(), Some(FOREVER));
        assert_eq!(of(&js, "content-type").as_deref(), Some("text/javascript; charset=utf-8"));
        for name in ["etag", "last-modified", "content-security-policy", "strict-transport-security"] {
            assert!(js.headers().contains_key(name), "{name}");
        }
        assert!(of(&js, "last-modified").unwrap().ends_with(" GMT"));

        let head = ask(Method::HEAD, "/assets/a.js", &[]).unwrap();
        assert!(head.body().is_empty() && of(&head, "content-length").as_deref() == Some("2"));
        let tag = of(&js, "etag").unwrap();
        let again = ask(Method::GET, "/assets/a.js", &[(header::IF_NONE_MATCH, &tag)]).unwrap();
        assert!(again.status() == StatusCode::NOT_MODIFIED && again.body().is_empty());

        let packed = ask(Method::GET, "/images/a.svg", &[(header::ACCEPT_ENCODING, "gzip, br")]).unwrap();
        assert_eq!((packed.body().as_ref(), of(&packed, "content-encoding").as_deref()), (&b"gz"[..], Some("gzip")));
        assert_eq!(of(&packed, "cache-control").as_deref(), Some(MONTH));
        assert_eq!(get("/images/a.svg").unwrap().body().as_ref(), b"svg");

        assert_eq!(of(&get("/favicon.svg").unwrap(), "cache-control"), None);
        let member = ask(Method::GET, "/favicon.svg", &[(header::COOKIE, "better-auth.session_token=x")]).unwrap();
        assert_eq!(of(&member, "cache-control").as_deref(), Some("private, no-cache"));

        for path in [
            "/../secret.txt",
            "/assets/../../secret.txt",
            "/%2e%2e/secret.txt",
            "//secret.txt",
            "/assets//a.js",
            "/assets/a.js/",
            "/.env.txt",
            "/link.txt",
            "/page.html",
            "/images/a.svg.gz",
            "/assets/none.js",
            "/assets",
        ] {
            assert!(get(path).is_none(), "{path}");
        }
        assert!(ask(Method::GET, "/assets/a.js", &[(header::RANGE, "bytes=0-1")]).is_none());
        assert!(ask(Method::POST, "/assets/a.js", &[]).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
