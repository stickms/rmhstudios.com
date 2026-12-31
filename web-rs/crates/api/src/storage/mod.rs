//! The object store (`lib/storage/s3.server.ts`): R2 or any S3 where `S3_*` names one, else a folder
//! (`LOCAL_STORAGE_DIR`, `.uploads`). Node and Rust keep the same keys in the same place.
//!
//! **A key is not checked for who may have it.** An endpoint that reads, replaces or deletes does that first, and makes
//! its key from a name that `keys::is_safe_filename` took.

pub mod keys;
pub mod sign;

use std::borrow::Cow;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, Response, StatusCode, Uri, header};
use http_body_util::Full;
use hyper::body::Incoming;
use md5::Md5;
use sha2::Digest;

use crate::fail::Fail;
use crate::js::At;
use crate::outbound;
use sign::{Credentials, encode};

/// How long the store may take to begin an answer, and to give or take a whole body.
const HEAD_PATIENCE: Duration = Duration::from_secs(30);
const BODY_PATIENCE: Duration = Duration::from_secs(300);
/// The largest object that is read whole into memory.
const MOST_WHOLE: usize = 1 << 30;

/// `purgeFromCdn`: has the CDN forget a file that was deleted, where one is set up. A failure is only said.
pub async fn purge(key: &str) {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (Some(url), Some(token)) = (set("CDN_PURGE_URL"), set("CDN_PURGE_TOKEN")) else { return };
    let body = serde_json::json!({ "key": key }).to_string();
    let request = Request::post(url)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Full::new(body.into()));
    let sent = match request {
        Ok(request) => outbound::send(request, HEAD_PATIENCE).await.map(drop),
        Err(error) => Err(Fail::broke(error)),
    };
    if let Err(error) = sent {
        eprintln!("[cdn] purge failed for {key}: {error:?}");
    }
}

struct S3 {
    /// `https://host[:port]`, without the bucket.
    origin: String,
    host: String,
    bucket: String,
    path_style: bool,
    credentials: Credentials,
}

enum Backend {
    S3(Box<S3>),
    Folder(PathBuf),
}

pub struct Storage(Backend);

/// An object as it is meant to be read: what was compressed for keeping is as it was again.
#[derive(Debug)]
pub struct Object {
    pub body: Bytes,
    pub content_type: String,
}

/// Which bytes: from `start` to `end`, both counted, or the last so many.
#[derive(Clone, Copy, Debug)]
pub enum ByteRange {
    From(u64, Option<u64>),
    Last(u64),
}

pub enum ObjectBody {
    Whole(Bytes),
    /// From the store, read as it is taken.
    Coming(Incoming),
}

/// An object, or a part of it, on its way.
pub struct ObjectStream {
    pub body: ObjectBody,
    pub content_type: String,
    pub length: u64,
    /// With a range: the first and last byte given, and how long the whole is.
    pub range: Option<(u64, u64, u64)>,
}

struct Kept {
    body: Bytes,
    content_type: String,
    brotli: bool,
}

fn header_of<B>(response: &Response<B>, name: header::HeaderName) -> Option<&str> {
    response.headers().get(name)?.to_str().ok()
}

/// `bytes <start>-<end>/<total>`.
fn content_range(value: &str) -> Option<(u64, u64, u64)> {
    let (range, total) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()?, total.parse().ok()?))
}

fn part_of(total: u64, range: ByteRange) -> Option<(u64, u64)> {
    let (start, end) = match range {
        ByteRange::From(start, end) => (start, end.unwrap_or(u64::MAX).min(total.saturating_sub(1))),
        ByteRange::Last(0) => return None,
        ByteRange::Last(count) => (total.saturating_sub(count), total.saturating_sub(1)),
    };
    (start < total && end >= start).then_some((start, end))
}

fn inflate(body: &Bytes) -> Option<Bytes> {
    let mut out = Vec::new();
    let reader = brotli::Decompressor::new(&body[..], 4096);
    reader.take(MOST_WHOLE as u64).read_to_end(&mut out).ok()?;
    Some(out.into())
}

impl Storage {
    /// As the environment says.
    pub fn from_env() -> Storage {
        let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let s3 = || {
            let endpoint = set("S3_ENDPOINT")?;
            // R2's dashboard gives an address with the bucket in it, so only the origin is taken.
            let uri: Uri = endpoint.parse().ok()?;
            let (scheme, host) = (uri.scheme_str()?, uri.authority()?.as_str());
            let bucket = set("S3_BUCKET")?;
            let path_style = std::env::var("S3_FORCE_PATH_STYLE").map_or(true, |style| style != "false");
            let host = if path_style { host.to_owned() } else { format!("{bucket}.{host}") };
            let credentials = Credentials {
                region: set("S3_REGION").unwrap_or_else(|| "us-east-1".to_owned()),
                access_key: set("S3_ACCESS_KEY_ID")?,
                secret_key: set("S3_SECRET_ACCESS_KEY")?,
            };
            let origin = format!("{scheme}://{host}");
            Some(Backend::S3(Box::new(S3 { origin, host, bucket, path_style, credentials })))
        };
        match s3() {
            Some(s3) => Storage(s3),
            None => Storage::folder(set("LOCAL_STORAGE_DIR").unwrap_or_else(|| ".uploads".to_owned())),
        }
    }

    pub fn folder(root: impl Into<PathBuf>) -> Storage {
        let root = root.into();
        Storage(Backend::Folder(std::path::absolute(&root).unwrap_or(root)))
    }

    /// Keeps `body` under `key`, made smaller where that changes nothing a reader sees (`compressForStorage`).
    pub async fn put(&self, key: &str, body: Bytes, content_type: &str) -> Result<(), Fail> {
        let kind = content_type.to_owned();
        let (smaller, encoding) = tokio::task::spawn_blocking(move || crate::compress::for_storage(body, &kind))
            .await
            .map_err(Fail::broke)?;
        match &self.0 {
            // A folder keeps no word of an encoding, so what would be Brotli's is written as it is.
            Backend::Folder(root) => {
                let body =
                    if encoding.is_some() { inflate(&smaller).ok_or_else(|| Fail::broke("brotli"))? } else { smaller };
                let file = local(root, key)?;
                if let Some(folder) = file.parent() {
                    tokio::fs::create_dir_all(folder).await.map_err(Fail::broke)?;
                }
                tokio::fs::write(&file, body).await.map_err(Fail::broke)?;
                let _ = tokio::fs::remove_file(marker(&file)).await;
                Ok(())
            }
            Backend::S3(s3) => {
                let mut headers = vec![("content-type", content_type.to_owned())];
                headers.extend(encoding.map(|encoding| ("content-encoding", encoding.to_owned())));
                s3.done(Method::PUT, key, "", headers, smaller).await.map(drop)
            }
        }
    }

    async fn kept(&self, key: &str) -> Result<Option<Kept>, Fail> {
        match &self.0 {
            Backend::Folder(root) => {
                let file = local(root, key)?;
                let body = match tokio::fs::read(&file).await {
                    Ok(body) => body,
                    Err(error) if is_missing(&error) => return Ok(None),
                    Err(error) => return Err(Fail::broke(error)),
                };
                // The mark that the asset sync leaves by what it compressed itself.
                let brotli = tokio::fs::read_to_string(marker(&file)).await.is_ok_and(|mark| mark.trim() == "br");
                Ok(Some(Kept { body: body.into(), content_type: keys::content_type(key).to_owned(), brotli }))
            }
            Backend::S3(s3) => {
                let Some(response) = s3.ask(Method::GET, key, "", Vec::new(), Bytes::new()).await? else {
                    return Ok(None);
                };
                let content_type =
                    header_of(&response, header::CONTENT_TYPE).unwrap_or("application/octet-stream").to_owned();
                let brotli = header_of(&response, header::CONTENT_ENCODING) == Some("br");
                let body = outbound::read(response.into_body(), MOST_WHOLE, BODY_PATIENCE).await?;
                Ok(Some(Kept { body, content_type, brotli }))
            }
        }
    }

    /// `getObjectEncoded`: the bytes as they are kept, their type, and whether they are Brotli's, for an endpoint that
    /// sends them so to whoever takes it. None when there is none.
    pub async fn stored(&self, key: &str) -> Result<Option<(Bytes, String, bool)>, Fail> {
        Ok(self.kept(key).await?.map(|kept| (kept.body, kept.content_type, kept.brotli)))
    }

    /// `getObject`: whole and decoded. None when there is none.
    pub async fn get(&self, key: &str) -> Result<Option<Object>, Fail> {
        let Some(Kept { body, content_type, brotli }) = self.kept(key).await? else { return Ok(None) };
        let body = if brotli { inflate(&body).unwrap_or(body) } else { body };
        Ok(Some(Object { body, content_type }))
    }

    /// `getObjectStream`: an object or a part of it, read as it is taken. None when there is none, when the range
    /// cannot be given, and when the object is kept compressed (ask `get` then).
    pub async fn open(&self, key: &str, range: Option<ByteRange>) -> Result<Option<ObjectStream>, Fail> {
        match range {
            Some(ByteRange::From(start, Some(end))) if end < start => return Ok(None),
            Some(ByteRange::Last(0)) => return Ok(None),
            _ => {}
        }
        match &self.0 {
            Backend::Folder(_) => {
                let Some(kept) = self.kept(key).await?.filter(|kept| !kept.brotli) else { return Ok(None) };
                let total = kept.body.len() as u64;
                let (body, given) = match range {
                    None => (kept.body, None),
                    Some(range) => {
                        let Some((start, end)) = part_of(total, range) else { return Ok(None) };
                        (kept.body.slice(start as usize..=end as usize), Some((start, end, total)))
                    }
                };
                let length = body.len() as u64;
                Ok(Some(ObjectStream {
                    body: ObjectBody::Whole(body),
                    content_type: kept.content_type,
                    length,
                    range: given,
                }))
            }
            Backend::S3(s3) => {
                let headers = range.map(|range| {
                    let value = match range {
                        ByteRange::From(start, end) => {
                            format!("bytes={start}-{}", end.map_or_else(String::new, |end| end.to_string()))
                        }
                        ByteRange::Last(count) => format!("bytes=-{count}"),
                    };
                    ("range", value)
                });
                let headers = headers.into_iter().collect();
                let Some(response) = s3.ask(Method::GET, key, "", headers, Bytes::new()).await? else {
                    return Ok(None);
                };
                let length = header_of(&response, header::CONTENT_LENGTH).and_then(|length| length.parse::<u64>().ok());
                let Some(length) = length else { return Ok(None) };
                if header_of(&response, header::CONTENT_ENCODING) == Some("br") {
                    return Ok(None);
                }
                let content_type = header_of(&response, header::CONTENT_TYPE)
                    .map_or_else(|| keys::content_type(key).to_owned(), str::to_owned);
                let given = range.map(|_| {
                    header_of(&response, header::CONTENT_RANGE).and_then(content_range).unwrap_or((
                        0,
                        length.saturating_sub(1),
                        length,
                    ))
                });
                let body = ObjectBody::Coming(response.into_body());
                Ok(Some(ObjectStream { body, content_type, length, range: given }))
            }
        }
    }

    /// `getObjectSize`, and `objectExists` with `is_some`. A store that cannot be asked says None, as Node's does.
    pub async fn size(&self, key: &str) -> Option<u64> {
        match &self.0 {
            Backend::Folder(root) => tokio::fs::metadata(local(root, key).ok()?).await.ok().map(|at| at.len()),
            Backend::S3(s3) => {
                let response = s3.ask(Method::HEAD, key, "", Vec::new(), Bytes::new()).await.ok()??;
                header_of(&response, header::CONTENT_LENGTH)?.parse().ok()
            }
        }
    }

    /// Deleting what is not there is not an error.
    pub async fn delete(&self, key: &str) -> Result<(), Fail> {
        match &self.0 {
            Backend::Folder(root) => {
                let file = local(root, key)?;
                match tokio::fs::remove_file(&file).await {
                    Err(error) if !is_missing(&error) => return Err(Fail::broke(error)),
                    _ => {}
                }
                let _ = tokio::fs::remove_file(marker(&file)).await;
                Ok(())
            }
            Backend::S3(s3) => s3.done(Method::DELETE, key, "", Vec::new(), Bytes::new()).await.map(drop),
        }
    }

    /// `listObjectEntries`: at most `most` keys under `prefix`, with when each was written. **A caller that gets `most`
    /// has not seen all** and may delete nothing on the strength of it.
    pub async fn list(&self, prefix: &str, most: usize) -> Result<Vec<(String, Option<At>)>, Fail> {
        match &self.0 {
            Backend::Folder(root) => {
                let folder = format!("{}/", prefix.strip_suffix('/').unwrap_or(prefix));
                let mut entries = match tokio::fs::read_dir(local(root, &folder)?).await {
                    Ok(entries) => entries,
                    Err(error) if is_missing(&error) => return Ok(Vec::new()),
                    Err(error) => return Err(Fail::broke(error)),
                };
                let mut found = Vec::new();
                while found.len() < most
                    && let Some(entry) = entries.next_entry().await.map_err(Fail::broke)?
                {
                    let Ok(about) = entry.metadata().await else { continue };
                    if !about.is_file() {
                        continue;
                    }
                    let written = about.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
                    let written = written.map(|since| At(since.as_millis() as i64));
                    found.push((format!("{folder}{}", entry.file_name().to_string_lossy()), written));
                }
                Ok(found)
            }
            Backend::S3(s3) => {
                let mut found = Vec::new();
                let mut token = String::new();
                loop {
                    let page = (most - found.len()).min(1000);
                    let mut query = vec![("list-type", "2".to_owned()), ("max-keys", page.to_string())];
                    query.push(("prefix", prefix.to_owned()));
                    if !token.is_empty() {
                        query.push(("continuation-token", token.clone()));
                    }
                    let mut query: Vec<String> =
                        query.iter().map(|(name, value)| format!("{}={}", encode(name), encode(value))).collect();
                    query.sort();
                    let body = s3.done(Method::GET, "", &query.join("&"), Vec::new(), Bytes::new()).await?;
                    let reply = String::from_utf8_lossy(&body);
                    for entry in reply.split("<Contents>").skip(1) {
                        let entry = entry.split("</Contents>").next().unwrap_or_default();
                        let written = tag(entry, "LastModified").and_then(|at| At::parse(&at));
                        if let Some(key) = tag(entry, "Key") {
                            found.push((key.into_owned(), written));
                        }
                    }
                    let more = tag(&reply, "IsTruncated").is_some_and(|more| more == "true");
                    token = if more {
                        tag(&reply, "NextContinuationToken").map(Cow::into_owned).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    if token.is_empty() || found.len() >= most {
                        return Ok(found);
                    }
                }
            }
        }
    }
}

fn is_missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)
}

fn marker(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".enc");
    PathBuf::from(name)
}

/// `localPath`: a key inside the folder, whatever it says.
fn local(root: &Path, key: &str) -> Result<PathBuf, Fail> {
    let mut safe = key.replace('\\', "/");
    // Runs of two or more dots go, as `/\.\.+/g` takes them.
    let mut clean = String::with_capacity(safe.len());
    let mut dots = 0;
    for c in safe.drain(..).chain(std::iter::once('\0')) {
        if c == '.' {
            dots += 1;
            continue;
        }
        if dots == 1 {
            clean.push('.');
        }
        dots = 0;
        if c != '\0' {
            clean.push(c);
        }
    }
    let mut file = root.to_path_buf();
    for part in Path::new(clean.trim_start_matches('/')).components() {
        match part {
            Component::Normal(part) => file.push(part),
            Component::CurDir => {}
            _ => return Err(Fail::broke("Invalid storage key")),
        }
    }
    Ok(file)
}

/// The text of the first `<name>` of a reply, its entities undone.
fn tag<'a>(xml: &'a str, name: &str) -> Option<Cow<'a, str>> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let to = from + xml[from..].find(&format!("</{name}>"))?;
    let text = &xml[from..to];
    if !text.contains('&') {
        return Some(Cow::Borrowed(text));
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let c = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(Cow::Owned(out))
}

impl S3 {
    fn request(
        &self,
        method: &Method,
        key: &str,
        query: &str,
        headers: &[(&str, String)],
        body: Bytes,
    ) -> Result<Request<Full<Bytes>>, Fail> {
        let bucket = if self.path_style { format!("/{}", encode(&self.bucket)) } else { String::new() };
        let path = format!("{bucket}/{}", key.split('/').map(encode).collect::<Vec<_>>().join("/"));
        let mut signed: Vec<(String, String)> = headers.iter().map(|(n, v)| ((*n).to_owned(), v.clone())).collect();
        signed.push(("host".to_owned(), self.host.clone()));
        let signed = sign::sign(method.as_str(), &path, query, signed, &body, &self.credentials, At::now());
        let mark = if query.is_empty() { "" } else { "?" };
        let mut request = Request::builder().method(method).uri(format!("{}{path}{mark}{query}", self.origin));
        for (name, value) in signed {
            request = request.header(name, value);
        }
        if method == Method::PUT || method == Method::POST {
            request = request.header(header::CONTENT_LENGTH, body.len());
        }
        request.body(Full::new(body)).map_err(Fail::broke)
    }

    /// The answer, its body unread. None for what is not there. Two more tries for what a retry can mend.
    async fn ask(
        &self,
        method: Method,
        key: &str,
        query: &str,
        headers: Vec<(&str, String)>,
        body: Bytes,
    ) -> Result<Option<Response<Incoming>>, Fail> {
        for tried in 0u32.. {
            let request = self.request(&method, key, query, &headers, body.clone())?;
            let last = tried == 2;
            let response = match outbound::send(request, HEAD_PATIENCE).await {
                Ok(response) => response,
                Err(error) if last => return Err(error),
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(50 << tried)).await;
                    continue;
                }
            };
            let status = response.status();
            if status.is_success() {
                return Ok(Some(response));
            }
            let retry = status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
            if retry && !last {
                tokio::time::sleep(Duration::from_millis(50 << tried)).await;
                continue;
            }
            let reply = outbound::read(response.into_body(), 64 * 1024, HEAD_PATIENCE).await.unwrap_or_default();
            let reply = String::from_utf8_lossy(&reply);
            let code = tag(&reply, "Code").map(Cow::into_owned);
            // A read of something that is not there: no such key, or a range past its end.
            let missing = match &code {
                Some(code) => code == "NoSuchKey" || code == "InvalidRange",
                None => method == Method::HEAD && status == StatusCode::NOT_FOUND,
            };
            if missing && (method == Method::GET || method == Method::HEAD) {
                return Ok(None);
            }
            return Err(Fail::broke(format!("the object store refused: {} {status}", code.unwrap_or_default())));
        }
        Err(Fail::broke("unreachable"))
    }

    /// For a request that must succeed: the whole answer.
    async fn done(
        &self,
        method: Method,
        key: &str,
        query: &str,
        headers: Vec<(&str, String)>,
        body: Bytes,
    ) -> Result<Bytes, Fail> {
        let Some(response) = self.ask(method, key, query, headers, body).await? else {
            return Err(Fail::broke("the object store has no such thing"));
        };
        outbound::read(response.into_body(), 16 << 20, BODY_PATIENCE).await
    }

    /// `putObjectVerified`'s check: the size and, for an object put in one piece, the MD5 as its ETag.
    async fn holds(&self, key: &str, body: &[u8]) -> Result<bool, Fail> {
        let Some(response) = self.ask(Method::HEAD, key, "", Vec::new(), Bytes::new()).await? else { return Ok(false) };
        let length = header_of(&response, header::CONTENT_LENGTH).and_then(|length| length.parse::<usize>().ok());
        let tag = header_of(&response, header::ETAG).map(|tag| tag.replace('"', "").to_ascii_lowercase());
        Ok(length == Some(body.len()) && tag == Some(sign::hex(&Md5::digest(body))))
    }
}

impl Storage {
    /// `putObjectVerified`: writes the bytes as they are and reads back that they arrived. Only for an S3 store, so that
    /// nobody deletes their own copy on the word of a folder.
    pub async fn put_verified(&self, key: &str, body: Bytes, content_type: &str) -> Result<bool, Fail> {
        let Backend::S3(s3) = &self.0 else {
            return Err(Fail::broke("put_verified needs object storage (S3_*)"));
        };
        let md5 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, Md5::digest(&body));
        let headers = vec![("content-type", content_type.to_owned()), ("content-md5", md5)];
        s3.done(Method::PUT, key, "", headers, body.clone()).await?;
        s3.holds(key, &body).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_stays_in_the_folder() {
        let root = Path::new("/r");
        for (key, file) in [
            ("a/b.png", "/r/a/b.png"),
            ("../../etc/passwd", "/r/etc/passwd"),
            ("/a", "/r/a"),
            ("a\\..\\b", "/r/a/b"),
            ("./a/./b", "/r/a/b"),
        ] {
            assert_eq!(local(root, key).unwrap(), Path::new(file), "{key}");
        }
    }

    #[tokio::test]
    async fn a_folder_keeps_and_gives_back() {
        let folder = std::env::temp_dir().join(format!("rmh-store-{}", crate::id::hex::<8>()));
        let store = Storage::folder(&folder);
        assert!(store.get("a/b.txt").await.unwrap().is_none());
        store.put("a/b.txt", "0123456789".into(), "text/plain").await.unwrap();
        assert_eq!(store.get("a/b.txt").await.unwrap().unwrap().body, "0123456789");
        let part = store.open("a/b.txt", Some(ByteRange::From(2, Some(3)))).await.unwrap().unwrap();
        assert_eq!((part.length, part.range), (2, Some((2, 3, 10))));
        let end = store.open("a/b.txt", Some(ByteRange::Last(3))).await.unwrap().unwrap();
        assert!(matches!(end.body, ObjectBody::Whole(body) if body == "789"));
        assert!(store.open("a/b.txt", Some(ByteRange::From(10, None))).await.unwrap().is_none());
        assert_eq!(store.list("a", 9).await.unwrap()[0].0, "a/b.txt");
        store.delete("a/b.txt").await.unwrap();
        store.delete("a/b.txt").await.unwrap();
        assert!(store.size("a/b.txt").await.is_none());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A store on this machine that keeps what it is given, and refuses what is not signed.
    async fn fake_s3() -> Storage {
        use std::collections::HashMap;
        use std::sync::{Arc, Mutex};

        use http_body_util::BodyExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let kept: Arc<Mutex<HashMap<String, Bytes>>> = Arc::default();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let kept = kept.clone();
                let serve = hyper::service::service_fn(move |request: Request<Incoming>| {
                    let kept = kept.clone();
                    async move {
                        let (parts, body) = request.into_parts();
                        assert!(
                            parts.headers[header::AUTHORIZATION].to_str().unwrap().starts_with("AWS4-HMAC-SHA256 ")
                        );
                        let body = body.collect().await.unwrap().to_bytes();
                        let key = parts.uri.path().to_owned();
                        let mut kept = kept.lock().unwrap();
                        let (status, body) = match parts.method {
                            Method::PUT => {
                                kept.insert(key, body);
                                (200, Bytes::new())
                            }
                            Method::DELETE => {
                                kept.remove(&key);
                                (204, Bytes::new())
                            }
                            _ => match kept.get(&key) {
                                Some(body) => (200, body.clone()),
                                None => (404, "<Error><Code>NoSuchKey</Code></Error>".into()),
                            },
                        };
                        let mut response = Response::new(Full::new(body));
                        *response.status_mut() = StatusCode::from_u16(status).unwrap();
                        Ok::<_, std::convert::Infallible>(response)
                    }
                });
                let io = hyper_util::rt::TokioIo::new(stream);
                tokio::spawn(hyper::server::conn::http1::Builder::new().serve_connection(io, serve));
            }
        });
        let credentials = Credentials { region: "auto".into(), access_key: "a".into(), secret_key: "b".into() };
        let origin = format!("http://{host}");
        Storage(Backend::S3(Box::new(S3 { origin, host, bucket: "bucket".into(), path_style: true, credentials })))
    }

    #[tokio::test]
    async fn a_store_keeps_and_gives_back() {
        let store = fake_s3().await;
        assert!(store.get("a/b.png").await.unwrap().is_none());
        store.put("a/b.png", "bytes".into(), "image/png").await.unwrap();
        assert_eq!(store.get("a/b.png").await.unwrap().unwrap().body, "bytes");
        assert_eq!(store.size("a/b.png").await, Some(5));
        store.delete("a/b.png").await.unwrap();
        assert!(store.get("a/b.png").await.unwrap().is_none());
    }
}
