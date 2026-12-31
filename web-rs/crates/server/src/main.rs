//! `rmh-web`: the site's web server (docs/web-rs.md). It draws the pages that have moved to Rust and hands every other
//! request to the Node app beside it. `server/web-cluster.mjs` starts both.
//!
//! PORT            where it listens (7005)
//! APP_PORT        where the Node app listens, on this machine
//! WEB_RS_BUILD    the file the Vite build left for it (.output/server/web-rs.json)
//! WEB_RS_CLIENT   the folder with what the browser runs (web-rs/client)
//! WEB_RS_MEMBERS  0 to leave signed-in readers to React, should their pages need to be taken back
//! WEB_RS_FILES    1 to send the build's static files from here (`files.rs`), else they are Node's
//! WEB_RS_API      0 to leave the whole API to Node, and WEB_RS_API_OFF for single endpoints (docs/rust-api.md)

mod asks;
mod bridge;
mod client;
mod document;
mod files;
// Read by its tests only, until `bridge.rs` takes its tables.
#[cfg(test)]
mod intl;
mod late;
mod pictures;
mod play;
mod proxy;
mod refusal;
mod share;
mod standalone;
mod visitor;

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::error::Error;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode, header};
use http_body_util::{Either, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use hyper_util::server::graceful::GracefulShutdown;
use site_api::metrics;
use site_ui::i18n::URL_LOCALES;
use site_ui::pages::Kept;
use site_ui::{Address, Page};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use asks::Asks;
use bridge::Bridge;
use client::Client;
use document::{Asked, Document, Documents};
use files::Files;
use late::Late;
use play::Games;
use proxy::Upstream;
use visitor::Visitor;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Whole, the app's own, or a page whose second half is still being drawn.
type Body = Either<Full<Bytes>, Either<Incoming, Late>>;

/// How long a page's answers may take before its frame goes ahead of them. A frame with still blocks for less time than
/// this is only a flicker.
const PATIENCE: Duration = Duration::from_millis(40);

/// How long a stop waits for answers under way. Docker kills the container ten seconds after asking.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(7);

struct Site {
    documents: Documents,
    client: Option<Client>,
    files: Option<Files>,
    members: bool,
    app: Arc<Upstream>,
    asks: Asks,
}

impl Site {
    async fn answer(self: &Arc<Self>, request: Request<Incoming>) -> Response<Body> {
        if let Some(api) = &self.app.api
            && let Some(found) = api.find(request.method(), request.uri().path())
        {
            return match api.answer(found, request).await {
                Ok(mut response) => match site_api::stream::take(&mut response) {
                    Some(events) => response.map(|_| Either::Right(Either::Right(Late::events(events)))),
                    None => response.map(|body| Either::Left(Full::new(body))),
                },
                Err(nodes) => self.app.send(nodes.map(|()| Either::Left(Full::default()))).await,
            };
        }
        if let Some(files) = &self.files
            && !request.uri().path().starts_with(client::BASE)
            && let Some(file) =
                files.answer(request.method(), request.uri().path(), request.headers(), is_https(&request))
        {
            return file.map(|body| Either::Left(Full::new(body)));
        }
        if let Some(own) = self.own(&request).await {
            return own;
        }
        // Who asked for a page, and would be shown it, is kept before the request goes.
        let reader = wants_page(&request).then(|| (Visitor::of(request.headers()).language(), is_https(&request)));
        let asked = reader.is_some().then(|| (request.uri().path().to_owned(), request.headers().clone()));
        let response = self.app.send(request.map(|body| Either::Right(Either::Left(body)))).await;
        match reader {
            Some((language, https)) if response.extensions().get::<proxy::NotUp>().is_some() => {
                whole_of(self.documents.down(language), https)
            }
            // Node's "not found" page gives way to the site's own, in the same frame as every Rust page.
            Some((language, https)) if nothing_there(&response) => {
                let (path, headers) = asked.unwrap_or_default();
                // A member keeps their own frame; one Node does not name is shown a visitor's.
                let viewer = if Visitor::of(&headers).session { self.app.viewer(&headers).await } else { None };
                match self.documents.missing(&path, language, viewer) {
                    Some(document) => {
                        let mut ours = whole_of(document, https);
                        ours.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                        ours.headers_mut().insert("server-timing", HeaderValue::from_static("rust"));
                        ours
                    }
                    None => response,
                }
            }
            _ => response,
        }
    }

    /// The answer, if it is Rust's to give.
    async fn own(self: &Arc<Self>, request: &Request<Incoming>) -> Option<Response<Body>> {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return None;
        }
        if let Some(name) = request.uri().path().strip_prefix(client::BASE) {
            if name == "pages.json" {
                return Some(json(site_ui::pages::moves().into()));
            }
            if let Some(table) = name.strip_suffix(".json").and_then(|name| self.documents.table(name)) {
                return Some(json(table));
            }
            let missing = || text(StatusCode::NOT_FOUND, "Not found");
            return Some(self.client.as_ref().and_then(|c| c.answer(name, request.headers())).unwrap_or_else(missing));
        }
        let visitor = Visitor::of(request.headers());
        // The same for everybody, and it asks the app for nothing (`standalone.rs`).
        if request.uri().path() == "/offline" {
            let offline = async { Some(whole_of(self.documents.offline(visitor.language()), is_https(request))) };
            return counted(request.method(), "/offline", offline).await;
        }
        if let Some(address) = Address::matched(site_ui::REFUSAL, request.uri().path(), request.uri().query()) {
            return Some(self.refusal(&address, &visitor));
        }
        if let Some((page, address)) = site_ui::pages::find_part(request.uri().path(), request.uri().query()) {
            return Some(self.part(request, page, address, &visitor).await);
        }
        if visitor.session && !self.members {
            return None;
        }
        if let Some((status, to)) = site_ui::pages::redirect(request.uri().path(), request.uri().query()) {
            let mut response = text(StatusCode::from_u16(status).ok()?, "");
            response.headers_mut().insert(header::LOCATION, HeaderValue::from_str(&to).ok()?);
            return Some(response);
        }
        if let Some(found) = self.documents.games.find(request.uri().path(), request.uri().query()) {
            let route = label(found.route);
            return counted(request.method(), route, self.game(request, found, &visitor)).await;
        }
        let med = site_med::pages::find(request.uri().path(), request.uri().query());
        let (page, address, named) = match med {
            Some((page, address)) => (page, address, None),
            None => site_ui::find(request.uri().path(), request.uri().query())?,
        };
        if page.visitors_only && visitor.session {
            return None;
        }
        if visitor.plain && matches!(page.path, "/login" | "/reset-password" | "/oauth/consent" | "/account/connect") {
            return None;
        }
        // A page that loads no script is the same either way.
        let has_css = !(page.script || visitor.session) || visitor.has_css(self.documents.css_cookie());
        let language = named.unwrap_or_else(|| visitor.language());
        let saving = visitor.data_saver;
        let asked = Asked { page, address, language, named, has_css, saving };
        counted(request.method(), page.path, self.page(request, asked, &visitor)).await
    }

    /// A full-screen game's page: a document of its own for each reader.
    async fn game(
        &self,
        request: &Request<Incoming>,
        found: play::Found<'_>,
        visitor: &Visitor<'_>,
    ) -> Option<Response<Body>> {
        let started = Instant::now();
        let viewer = if visitor.session { Some(self.app.viewer(request.headers()).await?.viewer) } else { None };
        // A page for members: Node says where anybody else goes.
        if found.members && viewer.as_ref().is_none_or(|viewer| viewer.user.is_none()) {
            return None;
        }
        // A shared link's head is made of what the link shows now. With no answer, Node draws the page.
        let path = request.uri().path();
        let head = match found.share {
            Some(share) => share.head(path, found.head, &self.app, request.headers()).await?,
            None => found.head.into(),
        };
        let mut response = Response::new(Either::Left(Full::default()));
        whole(&mut response, self.documents.game(&found, &head, path, visitor.language(), viewer.as_ref()));
        finish(&mut response, request, if visitor.session { document::PERSONAL } else { "private, no-cache" }, started);
        Some(response)
    }

    /// What a refused request says, or nothing when it has no sentence of the site's.
    fn refusal(&self, address: &Address, visitor: &Visitor<'_>) -> Response<Body> {
        let of = |name: &str| address.query(name).map(str::to_owned);
        let (code, said) = (of("code").unwrap_or_default(), of("said").unwrap_or_default());
        let named = address.query("lang").and_then(|code| URL_LOCALES.into_iter().find(|known| *known == code));
        let words = self.documents.refusal(named.unwrap_or_else(|| visitor.language()), &code, &said, of);
        let mut response = text(if words.is_some() { StatusCode::OK } else { StatusCode::NO_CONTENT }, "");
        response.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        *response.body_mut() = Either::Left(Full::new(words.unwrap_or_default().into()));
        response
    }

    /// A part of a page. The browser says what to do about one that does not come.
    async fn part(
        &self,
        request: &Request<Incoming>,
        page: &'static Page,
        address: Address,
        visitor: &Visitor<'_>,
    ) -> Response<Body> {
        let named = address.query("lang").and_then(|code| URL_LOCALES.into_iter().find(|known| *known == code));
        let language = named.unwrap_or_else(|| visitor.language());
        let asks = |of: Option<fn(&Address) -> Vec<String>>| of.map(|asks| asks(&address)).unwrap_or_default();
        let asks = [asks(page.asks), asks(page.member_asks.filter(|_| visitor.session))].concat();
        let viewer =
            async { if visitor.session { self.app.viewer(request.headers()).await.map(Some) } else { Some(None) } };
        let then = page.then.map(|then| {
            let address = &address;
            move |answers: &_| then(address, answers)
        });
        let (viewer, answers) = tokio::join!(viewer, self.asks.answers_then(&asks, then, request.headers(), false));
        let asked = Asked { page, address, language, named, has_css: true, saving: visitor.data_saver };
        let drawn = answers.zip(viewer).and_then(|(answers, viewer)| self.documents.part(&asked, &answers, viewer));
        let Some((status, html)) = drawn else { return text(StatusCode::BAD_GATEWAY, "Not drawn") };
        let mut response = Response::new(Either::Left(Full::new(html)));
        *response.status_mut() = status;
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
        headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        response
    }

    async fn page(
        self: &Arc<Self>,
        request: &Request<Incoming>,
        asked: Asked,
        visitor: &Visitor<'_>,
    ) -> Option<Response<Body>> {
        let started = Instant::now();
        let personal = visitor.session || visitor.fonts;
        let mut response = Response::new(Either::Left(Full::default()));
        let cache =
            if personal { document::PERSONAL } else { document::cache_control(asked.page, visitor, asked.named) };
        if personal || asked.page.asks.is_some() {
            let member_asks = asked.page.member_asks.filter(|_| visitor.session);
            let asks: Vec<_> =
                asked.page.asks.into_iter().chain(member_asks).flat_map(|asks| asks(&asked.address)).collect();
            let shared = !visitor.session && asked.page.kept != Kept::No;
            let viewer =
                async { if personal { self.app.viewer(request.headers()).await.map(Some) } else { Some(None) } };
            // A page Cloudflare keeps is drawn whole: nobody but the first reader in half a minute waits for it.
            if asked.page.early && !asks.is_empty() && cache.starts_with("private") {
                let (site, headers) = (self.clone(), request.headers().clone());
                let (then, address) = (asked.page.then, asked.address.clone());
                let mut answers = tokio::spawn(async move {
                    let then = then.map(|then| {
                        let address = &address;
                        move |answers: &_| then(address, answers)
                    });
                    site.asks.answers_then(&asks, then, &headers, shared).await
                });
                let Some(viewer) = viewer.await else { return self.broken(request, &asked, started) };
                match tokio::time::timeout(PATIENCE, &mut answers).await {
                    Ok(answers) => {
                        let Some(answers) = answers.ok().flatten() else {
                            return self.broken(request, &asked, started);
                        };
                        whole(&mut response, self.documents.draw(&asked, &answers, viewer)?);
                    }
                    Err(_) => match self.documents.early(&asked, viewer.clone()) {
                        Some(early) => {
                            *response.headers_mut() = early.headers;
                            let site = self.clone();
                            let rest = async move {
                                let answers = answers.await.ok().flatten();
                                site.documents.rest(&asked, answers, viewer, early.end)
                            };
                            *response.body_mut() = Either::Right(Either::Right(Late::new(early.start, rest)));
                        }
                        None => {
                            let Some(answers) = answers.await.ok().flatten() else {
                                return self.broken(request, &asked, started);
                            };
                            whole(&mut response, self.documents.draw(&asked, &answers, viewer)?);
                        }
                    },
                }
            } else {
                let then = asked.page.then.map(|then| {
                    let address = &asked.address;
                    move |answers: &_| then(address, answers)
                });
                let answers = self.asks.answers_then(&asks, then, request.headers(), shared);
                let (viewer, answers) = tokio::join!(viewer, answers);
                let (Some(answers), Some(viewer)) = (answers, viewer) else {
                    return self.broken(request, &asked, started);
                };
                whole(&mut response, self.documents.draw(&asked, &answers, viewer)?);
            }
        } else {
            let document = self.documents.kept(&asked)?;
            *response.headers_mut() = document.headers.clone();
            if document::is_fresh(&document, request.headers()) {
                *response.status_mut() = StatusCode::NOT_MODIFIED;
            } else {
                *response.body_mut() = Either::Left(Full::new(document.html.clone()));
            }
        }
        let cache = if response.status() == StatusCode::SERVICE_UNAVAILABLE { "no-store" } else { cache };
        finish(&mut response, request, cache, started);
        Some(response)
    }

    /// The page for a reader the app did not name in time, or whose answers did not come. React is not asked: it would
    /// wait for the same app.
    fn broken(&self, request: &Request<Incoming>, asked: &Asked, started: Instant) -> Option<Response<Body>> {
        let mut response = Response::new(Either::Left(Full::default()));
        whole(&mut response, self.documents.broken(asked, None)?);
        finish(&mut response, request, "no-store", started);
        Some(response)
    }
}

/// Counts a page's answer for the admin performance page, as `server/nitro/otel.ts` does, under its route and never its
/// address. A panic is counted as its error and answered. What is left to the app is the app's to count.
async fn counted(
    method: &Method,
    route: &'static str,
    work: impl Future<Output = Option<Response<Body>>>,
) -> Option<Response<Body>> {
    let started = Instant::now();
    let method = if *method == Method::HEAD { "HEAD" } else { "GET" };
    let mut work = std::pin::pin!(work);
    let caught = std::future::poll_fn(|context| {
        match std::panic::catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(context))) {
            Ok(poll) => poll.map(Ok),
            Err(_) => Poll::Ready(Err(())),
        }
    });
    let response = match caught.await {
        Ok(response) => response?,
        Err(()) => {
            metrics::error(&format!("{method} {route}"), "it panicked", None);
            text(StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error")
        }
    };
    metrics::request(method, route, response.status().as_u16(), started.elapsed(), 0);
    Some(response)
}

/// A game's route as a label that lasts. The build names them, so there are only so many.
fn label(route: &str) -> &'static str {
    static KNOWN: Mutex<BTreeSet<&str>> = Mutex::new(BTreeSet::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(label) = known.get(route) {
        return label;
    }
    let label = String::from(route).leak();
    known.insert(label);
    label
}

/// The headers a page is sent with that its document does not know.
fn finish(response: &mut Response<Body>, request: &Request<Incoming>, cache: &'static str, started: Instant) {
    let headers = response.headers_mut();
    // A document that says nobody may store it keeps saying so.
    if headers.get(header::CACHE_CONTROL).is_none_or(|said| said != document::UNKEPT) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    let timing = format!("rust, total;dur={:.3}", started.elapsed().as_secs_f64() * 1000.0);
    if let Ok(timing) = HeaderValue::from_str(&timing) {
        headers.insert("server-timing", timing);
    }
    if is_https(request) {
        let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
        headers.insert(header::STRICT_TRANSPORT_SECURITY, year);
    }
}

fn whole(response: &mut Response<Body>, document: Document) {
    *response.status_mut() = document.status;
    *response.headers_mut() = document.headers;
    *response.body_mut() = Either::Left(Full::new(document.html));
}

/// Whether Node answered a page that there is none.
fn nothing_there(response: &Response<Body>) -> bool {
    let kind = response.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    response.status() == StatusCode::NOT_FOUND && kind.is_some_and(|v| v.starts_with("text/html"))
}

/// A browser going somewhere, which is shown what it is sent. A script or a client of the API reads the plain words.
fn wants_page<B>(request: &Request<B>) -> bool {
    let accept = request.headers().get(header::ACCEPT).and_then(|v| v.to_str().ok());
    matches!(*request.method(), Method::GET | Method::HEAD) && accept.is_some_and(|v| v.contains("text/html"))
}

fn whole_of(document: Document, https: bool) -> Response<Body> {
    let mut response = Response::new(Either::Left(Full::default()));
    whole(&mut response, document);
    if https {
        let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
        response.headers_mut().insert(header::STRICT_TRANSPORT_SECURITY, year);
    }
    response
}

fn is_https<B>(request: &Request<B>) -> bool {
    let proto = request.headers().get("x-forwarded-proto").and_then(|v| v.to_str().ok());
    proto.and_then(|v| v.split(',').next()).is_some_and(|v| v.trim() == "https")
}

fn text(status: StatusCode, message: &'static str) -> Response<Body> {
    let mut response = Response::new(Either::Left(Full::new(Bytes::from_static(message.as_bytes()))));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn json(body: Bytes) -> Response<Body> {
    let mut response = Response::new(Either::Left(Full::new(body)));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300"));
    response
}

/// Answers on `listener` until `stop`, then lets what is under way finish.
async fn serve(listener: TcpListener, site: Arc<Site>, stop: impl Future<Output = ()>) {
    let connections = GracefulShutdown::new();
    // An idle connection is Apache's to close. If this side closed it, Apache could be sending on it at that instant,
    // and the visitor would get an error page (server/nitro/keepalive.ts).
    // So it waits longer than Node's 75 s. This also ends whoever sends a request's head a letter at a time. Never a
    // timer without the time: hyper's own is 30 s, and would close idle connections before Apache does.
    let mut server = hyper::server::conn::http1::Builder::new();
    server.timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(Duration::from_secs(80));
    tokio::pin!(stop);
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(error) => {
                    // Out of file descriptors, most likely: wait for some to come back.
                    eprintln!("[rmh-web] accept: {error}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
            () = &mut stop => break,
        };
        let _ = stream.set_nodelay(true);
        let site = site.clone();
        let service = service_fn(move |request| {
            let site = site.clone();
            async move { Ok::<_, Infallible>(site.answer(request).await) }
        });
        let connection = connections.watch(server.serve_connection(TokioIo::new(stream), service));
        // An error here is a reader who left.
        tokio::spawn(async move { drop(connection.await) });
    }
    drop(listener);
    // A write whose reader has left goes on without a connection, and is waited for too.
    // A stream would hold its connection for half an hour.
    site_api::stream::close_all();
    let ended = async {
        connections.shutdown().await;
        site_api::settled().await;
    };
    if tokio::time::timeout(SHUTDOWN_GRACE, ended).await.is_err() {
        eprintln!("[rmh-web] still answering after {} s, stopping anyway", SHUTDOWN_GRACE.as_secs());
    }
}

async fn listen(port: u16) -> std::io::Result<TcpListener> {
    // `::` takes IPv4 too, as Node's own default does; a machine without IPv6 has only the other.
    match TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).await {
        Ok(listener) => Ok(listener),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => Err(error),
        Err(_) => TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await,
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    site_ui::pages::add(
        [
            site_ladder::pages::PAGES,
            site_homes::pages::PAGES,
            site_cars::pages::PAGES,
            site_dunesday::pages::PAGES,
            site_doctrine::pages::PAGES,
            site_odds::pages::PAGES,
        ]
        .concat(),
    );
    let port = |name: &str| std::env::var(name).ok().map(|v| v.parse::<u16>().map_err(|e| format!("{name}={v}: {e}")));
    let own = port("PORT").transpose()?.unwrap_or(7005);
    let app = port("APP_PORT").transpose()?.ok_or("APP_PORT is not set")?;
    let build = std::env::var_os("WEB_RS_BUILD").map_or_else(|| ".output/server/web-rs.json".into(), PathBuf::from);
    let client = std::env::var_os("WEB_RS_CLIENT").map_or_else(|| "web-rs/client".into(), PathBuf::from);
    let mut client = Client::load(&client)?;
    // Beside the bridge's file, since the games' pages are the Vite build's too.
    let play = build.parent().unwrap_or(&build).join("play");
    client.add(Games::files(&play));
    let games = Games::load(play, &client.games)?;
    let bridge = Bridge::load(&build)?;
    // Beside the folder the bridge's file is in.
    let files = match build.parent().and_then(|server| server.parent()) {
        Some(output) if std::env::var("WEB_RS_FILES").is_ok_and(|on| on == "1") => {
            Some(Files::new(&output.join("public"), &bridge)?)
        }
        _ => None,
    };
    let api = match bridge.open_api() {
        Ok(api) => {
            api.start();
            println!("[rmh-web] {} endpoints of the API are Rust's", api.len());
            Some(Arc::new(api))
        }
        Err(why) => {
            eprintln!("[rmh-web] the API is Node's alone: {why}");
            None
        }
    };
    let app = Arc::new(Upstream::new(format!("127.0.0.1:{app}").parse()?, api));
    let site = Site {
        documents: Documents::new(bridge, Some(client.entry.clone())).with_games(games),
        client: Some(client),
        files,
        members: !site_api::is_off("WEB_RS_MEMBERS"),
        asks: Asks::new(app.clone()),
        app,
    };
    let (mut term, mut int) = (signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?);
    let listener = listen(own).await?;
    println!("[rmh-web] listening on {own}");
    serve(listener, Arc::new(site), async {
        tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
    })
    .await;
    Ok(())
}

fn main() -> std::process::ExitCode {
    // Its work is copying bytes between sockets; the Node workers beside it need the rest.
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(2);
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(threads).enable_all().build();
    match runtime.map_err(Into::into).and_then(|runtime| runtime.block_on(run())) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[rmh-web] cannot start: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
