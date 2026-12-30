//! The listener: `/health`, `/internal/metrics`, and Engine.IO's two transports under the socket path.

use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http::{HeaderValue, Method, Request, Response, StatusCode, header};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use crate::hub::App;
use crate::sio::{self, Conn, Packet};
use crate::{log, metrics};

type Answer = Response<Full<Bytes>>;
type Socket = WebSocketStream<TokioIo<hyper::upgrade::Upgraded>>;

/// How long a connection may stay without asking for a namespace.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(45);
const UPGRADE_TIMEOUT: Duration = Duration::from_secs(10);
const RECORD_SEPARATOR: char = '\u{1e}';

pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    match TcpListener::bind(("::", port)).await {
        Ok(listener) => Ok(listener),
        Err(_) => TcpListener::bind(("0.0.0.0", port)).await,
    }
}

pub async fn accept(app: Arc<App>, listener: TcpListener) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                // Out of file descriptors, say: wait, and go on.
                log::error("accept_failed", json!({ "error": error.to_string() }));
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let _ = stream.set_nodelay(true);
        let app = app.clone();
        tokio::spawn(async move {
            let service = service_fn(move |request| {
                let app = app.clone();
                async move { Ok::<_, std::convert::Infallible>(answer(app, request).await) }
            });
            let mut http = hyper::server::conn::http1::Builder::new();
            http.timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(60));
            // An error here is a client that went away.
            let _ = http.serve_connection(TokioIo::new(stream), service).with_upgrades().await;
        });
    }
}

fn reply(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Answer {
    let mut response = Response::new(Full::new(body.into()));
    *response.status_mut() = status;
    if !kind.is_empty() {
        response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    }
    response
}

/// Engine.IO's refusals.
fn refused(status: StatusCode, code: u8, message: &str) -> Answer {
    reply(status, "application/json", json!({ "code": code, "message": message }).to_string())
}

fn text(body: String) -> Answer {
    reply(StatusCode::OK, "text/plain; charset=UTF-8", body)
}

fn same_token(given: &str, expected: &str) -> bool {
    Sha256::digest(given).iter().zip(Sha256::digest(expected).iter()).fold(0, |differs, (a, b)| differs | (a ^ b)) == 0
}

async fn answer(app: Arc<App>, request: Request<Incoming>) -> Answer {
    let path = request.uri().path();
    let get = request.method() == Method::GET;
    if path == "/internal/metrics" && get {
        if let Some(expected) = &app.cfg.metrics_token {
            let given = request.headers().get("x-internal-token").and_then(|v| v.to_str().ok());
            if !given.is_some_and(|given| same_token(given, expected)) {
                return reply(StatusCode::FORBIDDEN, "application/json", r#"{"error":"Forbidden"}"#);
            }
        }
        let connected = app.conns.lock().unwrap_or_else(PoisonError::into_inner).len();
        let rooms = app.lock().io.rooms_len();
        let uptime = app.started.elapsed().as_secs();
        let snapshot = metrics::snapshot(&app.metrics, connected, rooms, app.db.state(), uptime);
        return reply(StatusCode::OK, "application/json", snapshot.to_string());
    }
    if request.uri().path_and_query().is_some_and(|p| p.as_str() == "/health") && get {
        let body = json!({ "status": "ok", "uptime": app.started.elapsed().as_secs_f64() });
        return reply(StatusCode::OK, "application/json", body.to_string());
    }
    if !path.starts_with(&app.cfg.socket_path) {
        return reply(StatusCode::NOT_FOUND, "", "");
    }
    let origin = HeaderValue::from_str(&app.cfg.cors_origin).ok();
    let mut response =
        if request.method() == Method::OPTIONS { preflight(&request) } else { engine(app, request).await };
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        let headers = response.headers_mut();
        if let Some(origin) = origin {
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        }
        headers.insert(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, HeaderValue::from_static("true"));
        headers.append(header::VARY, HeaderValue::from_static("Origin"));
    }
    response
}

fn preflight(request: &Request<Incoming>) -> Answer {
    let mut response = reply(StatusCode::NO_CONTENT, "", "");
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET,POST"));
    if let Some(asked) = request.headers().get(header::ACCESS_CONTROL_REQUEST_HEADERS) {
        headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, asked.clone());
    }
    response
}

async fn engine(app: Arc<App>, mut request: Request<Incoming>) -> Answer {
    let query = request.uri().query().unwrap_or("");
    let asked = |name: &str| {
        url::form_urlencoded::parse(query.as_bytes()).find(|(key, _)| key == name).map(|(_, v)| v.into_owned())
    };
    let (eio, transport, sid) = (asked("EIO"), asked("transport"), asked("sid"));
    let websocket = transport.as_deref() == Some("websocket");
    if !websocket && transport.as_deref() != Some("polling") {
        return refused(StatusCode::BAD_REQUEST, 0, "Transport unknown");
    }
    let conn = match &sid {
        Some(sid) => match app.conns.lock().unwrap_or_else(PoisonError::into_inner).get(sid) {
            Some(conn) => Some(conn.clone()),
            None => return refused(StatusCode::BAD_REQUEST, 1, "Session ID unknown"),
        },
        None => None,
    };
    if conn.is_none() {
        if request.method() != Method::GET {
            return refused(StatusCode::BAD_REQUEST, 2, "Bad handshake method");
        }
        if eio.as_deref() != Some("4") {
            return refused(StatusCode::BAD_REQUEST, 5, "Unsupported protocol version");
        }
    }

    if websocket {
        let upgrade =
            request.headers().get(header::UPGRADE).is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"websocket"));
        let key = request.headers().get("sec-websocket-key").map(|key| derive_accept_key(key.as_bytes()));
        let Some(accept) = key.filter(|_| upgrade && request.method() == Method::GET) else {
            return refused(StatusCode::BAD_REQUEST, 3, "Bad request");
        };
        if conn.as_ref().is_some_and(|conn| conn.upgraded.load(Ordering::Relaxed)) {
            return refused(StatusCode::BAD_REQUEST, 3, "Bad request");
        }
        let most = app.cfg.max_buffer;
        let upgraded = hyper::upgrade::on(&mut request);
        tokio::spawn(async move {
            let Ok(upgraded) = upgraded.await else { return };
            let config = WebSocketConfig::default().max_message_size(Some(most)).max_frame_size(Some(most));
            let socket = WebSocketStream::from_raw_socket(TokioIo::new(upgraded), Role::Server, Some(config)).await;
            match conn {
                None => run_socket(app.clone(), open(&app, true), socket).await,
                Some(conn) => upgrade_socket(app, conn, socket).await,
            }
        });
        let mut response = reply(StatusCode::SWITCHING_PROTOCOLS, "", "");
        let headers = response.headers_mut();
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
        if let Ok(accept) = HeaderValue::from_str(&accept) {
            headers.insert("sec-websocket-accept", accept);
        }
        return response;
    }

    let Some(conn) = conn else {
        let conn = open(&app, false);
        let (packets, _) = conn.take();
        return text(packets.join("\u{1e}"));
    };
    if conn.upgraded.load(Ordering::Relaxed) {
        return refused(StatusCode::BAD_REQUEST, 3, "Bad request");
    }
    match *request.method() {
        Method::GET => poll(app, conn).await,
        Method::POST => {
            let body = Limited::new(request.into_body(), app.cfg.max_buffer).collect().await;
            let Ok(body) = body else {
                lose(&app, &conn, "transport error");
                return reply(StatusCode::PAYLOAD_TOO_LARGE, "", "");
            };
            let Ok(body) = String::from_utf8(body.to_bytes().into()) else {
                lose(&app, &conn, "parse error");
                return refused(StatusCode::BAD_REQUEST, 3, "Bad request");
            };
            for packet in body.split(RECORD_SEPARATOR) {
                if conn.is_closing() {
                    break;
                }
                receive(&app, &conn, packet);
            }
            reply(StatusCode::OK, "text/html", "ok")
        }
        _ => refused(StatusCode::BAD_REQUEST, 3, "Bad request"),
    }
}

/// A new session, with its open packet queued and its heartbeat running.
fn open(app: &Arc<App>, websocket: bool) -> Arc<Conn> {
    let conn = Conn::new();
    conn.upgraded.store(websocket, Ordering::Relaxed);
    let upgrades: &[&str] = if websocket { &[] } else { &["websocket"] };
    let hello = json!({
        "sid": conn.id,
        "upgrades": upgrades,
        "pingInterval": app.cfg.ping_interval,
        "pingTimeout": app.cfg.ping_timeout,
        "maxPayload": app.cfg.max_buffer,
    });
    conn.send(format!("0{hello}"));
    app.conns.lock().unwrap_or_else(PoisonError::into_inner).insert(conn.id.clone(), conn.clone());

    let (heart, beating) = (app.clone(), conn.clone());
    tokio::spawn(async move {
        let (interval, timeout) =
            (Duration::from_millis(heart.cfg.ping_interval), Duration::from_millis(heart.cfg.ping_timeout));
        loop {
            tokio::time::sleep(interval).await;
            if beating.is_closing() {
                // A polling client that never comes for its last packets, or one given up for not reading.
                tokio::time::sleep(timeout).await;
                lose(&heart, &beating, "transport close");
                break;
            }
            beating.send("2".to_owned());
            if tokio::time::timeout(timeout, beating.ponged.notified()).await.is_err() {
                lose(&heart, &beating, "ping timeout");
                break;
            }
        }
        forget(&heart, &beating);
    });
    let (app, waiting) = (app.clone(), conn.clone());
    tokio::spawn(async move {
        tokio::time::sleep(CONNECT_TIMEOUT).await;
        if !waiting.connected.load(Ordering::Relaxed) {
            lose(&app, &waiting, "forced close");
        }
    });
    conn
}

fn forget(app: &App, conn: &Conn) {
    app.conns.lock().unwrap_or_else(PoisonError::into_inner).remove(&conn.id);
}

/// The transport is gone, or must go.
fn lose(app: &Arc<App>, conn: &Conn, reason: &str) {
    conn.close();
    forget(app, conn);
    app.connection_lost(conn, reason);
}

/// An Engine.IO packet from a client.
fn receive(app: &Arc<App>, conn: &Arc<Conn>, packet: &str) {
    match packet.as_bytes().first() {
        Some(b'4') => match sio::decode(&packet[1..]) {
            None => lose(app, conn, "parse error"),
            Some(Packet::Connect { nsp, auth }) if nsp == "/" => {
                if !conn.connected.swap(true, Ordering::Relaxed) {
                    app.connect(conn.clone(), auth);
                }
            }
            Some(Packet::Connect { nsp, .. }) => {
                conn.send(format!("44{nsp},{}", json!({ "message": "Invalid namespace" })));
            }
            Some(Packet::Disconnect { nsp }) if nsp == "/" => {
                app.connection_lost(conn, "client namespace disconnect");
                conn.connected.store(false, Ordering::Relaxed);
            }
            Some(Packet::Event { nsp, name, payload }) if nsp == "/" => app.event(conn, &name, payload.as_ref()),
            Some(_) => {}
        },
        Some(b'3') => conn.ponged.notify_one(),
        Some(b'1') => lose(app, conn, "transport close"),
        Some(b'2' | b'6') => {}
        _ => lose(app, conn, "parse error"),
    }
}

/// A long poll: held until there is something to say.
async fn poll(app: Arc<App>, conn: Arc<Conn>) -> Answer {
    /// The client going away drops the request's future, which ends the session.
    struct Held {
        app: Arc<App>,
        conn: Arc<Conn>,
        answered: bool,
    }
    impl Drop for Held {
        fn drop(&mut self) {
            self.conn.waits(false);
            self.conn.polling.store(false, Ordering::Relaxed);
            if !self.answered {
                lose(&self.app, &self.conn, "transport close");
            }
        }
    }
    if conn.polling.swap(true, Ordering::Relaxed) {
        lose(&app, &conn, "transport error");
        return refused(StatusCode::BAD_REQUEST, 3, "Bad request");
    }
    let mut held = Held { app: app.clone(), conn: conn.clone(), answered: false };
    let (packets, closing) = loop {
        let mut readable = std::pin::pin!(conn.readable.notified());
        readable.as_mut().enable();
        if conn.upgraded.load(Ordering::Relaxed) {
            break (vec!["6".to_owned()], false);
        }
        let (packets, closing) = conn.take();
        if !packets.is_empty() || closing {
            break (packets, closing);
        }
        conn.waits(true);
        readable.await;
        conn.waits(false);
    };
    held.answered = true;
    let mut body = packets.join("\u{1e}");
    if closing {
        if !body.is_empty() {
            body.push(RECORD_SEPARATOR);
        }
        body.push('1');
        // Nothing to say of a socket the hub has taken out already; one given up for not reading is taken out here.
        lose(&app, &conn, "transport close");
    }
    text(body)
}

/// The probe, then the switch from polling.
async fn upgrade_socket(app: Arc<App>, conn: Arc<Conn>, mut socket: Socket) {
    let switched = tokio::time::timeout(UPGRADE_TIMEOUT, async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Text(packet))) if packet.as_str() == "2probe" => {
                    socket.send(Message::Text(Utf8Bytes::from_static("3probe"))).await.ok()?;
                    // Ends the poll in flight, so that the client can leave it.
                    conn.send("6".to_owned());
                }
                Some(Ok(Message::Text(packet))) if packet.as_str() == "5" => return Some(()),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return None,
            }
        }
    })
    .await;
    if matches!(switched, Ok(Some(()))) && !conn.is_closing() {
        conn.upgraded.store(true, Ordering::Relaxed);
        conn.readable.notify_waiters();
        run_socket(app, conn, socket).await;
    }
}

/// Writes the queue and reads packets until either side ends.
async fn run_socket(app: Arc<App>, conn: Arc<Conn>, socket: Socket) {
    let (mut sink, mut stream) = socket.split();
    let writing = conn.clone();
    let writer = tokio::spawn(async move {
        loop {
            let mut readable = std::pin::pin!(writing.readable.notified());
            readable.as_mut().enable();
            let (packets, closing) = writing.take();
            let idle = packets.is_empty();
            for packet in packets {
                if sink.feed(Message::Text(packet.into())).await.is_err() {
                    return;
                }
            }
            if sink.flush().await.is_err() {
                return;
            }
            if closing {
                let _ = sink.close().await;
                return;
            }
            if idle {
                writing.waits(true);
                readable.await;
                writing.waits(false);
            }
        }
    });
    let reason = loop {
        tokio::select! {
            message = stream.next() => match message {
                Some(Ok(Message::Text(packet))) => receive(&app, &conn, packet.as_str()),
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Binary(_))) => break "parse error",
                Some(Ok(Message::Close(_))) | None => break "transport close",
                Some(Err(_)) => break "transport error",
            },
        }
        if conn.is_closing() {
            break "forced close";
        }
    };
    lose(&app, &conn, reason);
    // The writer sends what is left, then closes; a client that does not read is not waited for long.
    let abort = writer.abort_handle();
    if tokio::time::timeout(Duration::from_secs(5), writer).await.is_err() {
        abort.abort();
    }
}
