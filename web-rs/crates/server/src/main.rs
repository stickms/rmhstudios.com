//! `rmh-web`: the site's web server (docs/web-rs.md). It draws the pages that have moved to Rust and hands every other
//! request to the Node app beside it. `server/web-cluster.mjs` starts both.
//!
//! PORT            where it listens (7005)
//! APP_PORT        where the Node app listens, on this machine
//! WEB_RS_BUILD    the file the Vite build left for it (.output/server/web-rs.json)

mod bridge;
mod document;
mod proxy;
mod visitor;

use std::convert::Infallible;
use std::error::Error;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode, header};
use http_body_util::{Either, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use hyper_util::server::graceful::GracefulShutdown;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use bridge::Bridge;
use document::Documents;
use proxy::Upstream;
use visitor::Visitor;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

type Body = Either<Full<Bytes>, Incoming>;

/// How long a stop waits for answers under way. Docker kills the container ten seconds after asking.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(7);

struct Site {
    documents: Documents,
    app: Upstream,
}

impl Site {
    async fn answer(&self, request: Request<Incoming>) -> Response<Body> {
        match self.page(&request) {
            Some(page) => page,
            None => self.app.send(request).await,
        }
    }

    /// The page the request asks for, if it is one Rust draws for this reader.
    fn page(&self, request: &Request<Incoming>) -> Option<Response<Body>> {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return None;
        }
        let (page, address) = site_ui::find(request.uri().path())?;
        let started = Instant::now();
        let visitor = Visitor::of(request.headers());
        if visitor.personal {
            return None;
        }
        let document = self.documents.get(page, address.unwrap_or_else(|| visitor.language()), address)?;
        let fresh = document::is_fresh(&document, request.headers());
        let body = if fresh { Bytes::new() } else { document.html.clone() };
        let mut response = Response::new(Either::Left(Full::new(body)));
        *response.status_mut() = if fresh { StatusCode::NOT_MODIFIED } else { StatusCode::OK };
        *response.headers_mut() = document.headers.clone();
        let headers = response.headers_mut();
        let cache = document::cache_control(page, &visitor, address);
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        let timing = format!("rust, total;dur={:.3}", started.elapsed().as_secs_f64() * 1000.0);
        if let Ok(timing) = HeaderValue::from_str(&timing) {
            headers.insert("server-timing", timing);
        }
        if is_https(request) {
            let year = HeaderValue::from_static("max-age=31536000; includeSubDomains");
            headers.insert(header::STRICT_TRANSPORT_SECURITY, year);
        }
        Some(response)
    }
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

/// Answers on `listener` until `stop`, then lets what is under way finish.
async fn serve(listener: TcpListener, site: Arc<Site>, stop: impl Future<Output = ()>) {
    let connections = GracefulShutdown::new();
    // An idle connection is Apache's to close. If this side closed it, Apache could be sending on it at that instant,
    // and the visitor would get an error page (server/nitro/keepalive.ts).
    let server = hyper::server::conn::http1::Builder::new();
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
    if tokio::time::timeout(SHUTDOWN_GRACE, connections.shutdown()).await.is_err() {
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
    let port = |name: &str| std::env::var(name).ok().map(|v| v.parse::<u16>().map_err(|e| format!("{name}={v}: {e}")));
    let own = port("PORT").transpose()?.unwrap_or(7005);
    let app = port("APP_PORT").transpose()?.ok_or("APP_PORT is not set")?;
    let build = std::env::var_os("WEB_RS_BUILD").map_or_else(|| ".output/server/web-rs.json".into(), PathBuf::from);
    let site = Site {
        documents: Documents::new(Bridge::load(&build)?),
        app: Upstream::new(format!("127.0.0.1:{app}").parse()?),
    };
    let (mut term, mut int) = (signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?);
    let listener = listen(own).await?;
    println!("[rmh-web] listening on {own}, in front of {app}");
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
