//! The server end to end, with a stand-in for the Node app that says what it was sent.

use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use super::*;

/// Answers each request with its own text, and `/slow` in two parts, the second when told to.
async fn stand_in(listener: TcpListener, second_part: oneshot::Receiver<()>) {
    let mut second_part = Some(second_part);
    loop {
        let (mut stream, _) = listener.accept().await.unwrap();
        let second_part = second_part.take();
        tokio::spawn(async move {
            let request = read_until(&mut stream, "\r\n\r\n").await;
            let head = "HTTP/1.1 200 OK\r\nset-cookie: a=1\r\nset-cookie: b=2\r\nkeep-alive: timeout=75\r\n";
            if request.starts_with("GET /slow ") {
                stream
                    .write_all(format!("{head}transfer-encoding: chunked\r\n\r\n3\r\none\r\n").as_bytes())
                    .await
                    .unwrap();
                second_part.unwrap().await.unwrap();
                stream.write_all(b"3\r\ntwo\r\n0\r\n\r\n").await.unwrap();
            } else {
                let answer = format!("{head}content-length: {}\r\nconnection: close\r\n\r\n{request}", request.len());
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
        });
    }
}

async fn read_until(stream: &mut TcpStream, end: &str) -> String {
    let mut text = Vec::new();
    while !String::from_utf8_lossy(&text).contains(end) {
        let mut buffer = [0; 4096];
        let n = stream.read(&mut buffer).await.unwrap();
        assert!(n > 0, "closed after {}", String::from_utf8_lossy(&text));
        text.extend_from_slice(&buffer[..n]);
    }
    String::from_utf8(text).unwrap()
}

struct Running {
    address: std::net::SocketAddr,
    second_part: Option<oneshot::Sender<()>>,
    stop: Option<oneshot::Sender<()>>,
    server: tokio::task::JoinHandle<()>,
}

async fn start() -> Running {
    let app = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let authority = app.local_addr().unwrap().to_string().parse().unwrap();
    let (second_part, on_second_part) = oneshot::channel();
    tokio::spawn(stand_in(app, on_second_part));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = Arc::new(Upstream::new(authority, None));
    let site = Site {
        documents: Documents::new(bridge::for_tests(), None),
        client: None,
        files: None,
        members: false,
        asks: Asks::new(app.clone()),
        app,
    };
    let (stop, on_stop) = oneshot::channel();
    let server = tokio::spawn(serve(listener, Arc::new(site), async { drop(on_stop.await) }));
    Running { address, second_part: Some(second_part), stop: Some(stop), server }
}

impl Running {
    async fn send(&self, request: &str) -> TcpStream {
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        stream
    }

    async fn ask(&self, request: &str) -> String {
        let mut answer = String::new();
        self.send(request).await.read_to_string(&mut answer).await.unwrap();
        answer
    }
}

const END: &str = "host: rmhstudios.com\r\nconnection: close\r\n\r\n";

#[tokio::test]
async fn a_page_it_has_is_drawn_here_and_kept_by_its_tag() {
    let site = start().await;
    let answer = site.ask(&format!("GET /privacy?utm=x HTTP/1.1\r\nx-forwarded-proto: https\r\n{END}")).await;
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("<title>Privacy Policy | RMH Studios</title>"));
    for header in ["server-timing: rust", "s-maxage=30", "vary: Accept-Language", "strict-transport-security: max-age"]
    {
        assert!(answer.contains(header), "{header}");
    }
    let tag = answer.split("etag: ").nth(1).unwrap().lines().next().unwrap();
    let again = site.ask(&format!("GET /privacy HTTP/1.1\r\nif-none-match: {tag}\r\n{END}")).await;
    assert!(again.starts_with("HTTP/1.1 304") && again.ends_with("\r\n\r\n"));
    let head = site.ask(&format!("HEAD /privacy HTTP/1.1\r\n{END}")).await;
    assert!(head.starts_with("HTTP/1.1 200") && head.ends_with("\r\n\r\n"));
}

#[tokio::test]
async fn everything_else_reaches_the_app_as_it_was_sent() {
    let site = start().await;
    let request = "POST /api/x?a=%20b&c HTTP/1.1\r\nx-forwarded-for: 1.1.1.1, 2.2.2.2\r\nx-mine: 1\r\nconnection: x-mine, close\r\nhost: rmhstudios.com\r\ncontent-length: 0\r\n\r\n";
    let answer = site.ask(request).await;
    for part in ["POST /api/x?a=%20b&c HTTP/1.1", "host: rmhstudios.com", "x-forwarded-for: 1.1.1.1, 2.2.2.2\r\n"] {
        assert!(answer.contains(part), "{part} in {answer}");
    }
    assert!(!answer.contains("x-mine") && !answer.contains("keep-alive"), "{answer}");
    assert!(answer.contains("set-cookie: a=1\r\nset-cookie: b=2\r\n"));
}

#[tokio::test]
async fn a_signed_in_reader_gets_the_apps_page() {
    let site = start().await;
    let answer = site.ask(&format!("GET /privacy HTTP/1.1\r\ncookie: x=1; better-auth.session_token=y\r\n{END}")).await;
    assert!(answer.contains("GET /privacy HTTP/1.1"), "{answer}");
}

#[tokio::test]
async fn an_answer_arrives_as_it_is_written_and_a_stop_waits_for_it() {
    let mut site = start().await;
    let mut stream = site.send(&format!("GET /slow HTTP/1.1\r\n{END}")).await;
    assert!(read_until(&mut stream, "one").await.starts_with("HTTP/1.1 200"));
    site.stop.take().unwrap().send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(TcpStream::connect(site.address).await.is_err(), "a stopping server takes no new connection");
    site.second_part.take().unwrap().send(()).unwrap();
    read_until(&mut stream, "two").await;
    drop(stream);
    site.server.await.unwrap();
}

#[tokio::test]
async fn an_app_that_is_not_up_is_a_503() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    // Port 9 (discard) has no listener.
    let app = Arc::new(Upstream::new("127.0.0.1:9".parse().unwrap(), None));
    let site = Site {
        documents: Documents::new(bridge::for_tests(), None),
        client: None,
        files: None,
        members: false,
        asks: Asks::new(app.clone()),
        app,
    };
    let server = tokio::spawn(serve(listener, Arc::new(site), std::future::pending()));
    let running = Running { address, second_part: None, stop: None, server };
    let answer = running.ask(&format!("GET /api/health HTTP/1.1\r\n{END}")).await;
    assert!(answer.starts_with("HTTP/1.1 503") && answer.contains("retry-after: 5"));
    assert!(answer.contains("content-type: text/plain"), "{answer}");
    // A browser is shown a page, which nobody may keep, and which does not write the address out.
    let asked = format!("GET /%3Cscript%3Esecret HTTP/1.1\r\naccept: text/html,*/*\r\n{END}");
    let answer = running.ask(&asked).await;
    assert!(answer.starts_with("HTTP/1.1 503") && answer.contains("retry-after: 5"), "{answer}");
    assert!(answer.contains("cache-control: no-store") && answer.contains("noindex"), "{answer}");
    assert!(answer.contains("status.rmhstudios.com") && !answer.contains("secret"), "{answer}");
    // And the offline page is here without the app.
    let answer = running.ask(&format!("GET /offline HTTP/1.1\r\n{END}")).await;
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("cache-control: private, no-cache"), "{answer}");
    running.server.abort();
}

#[tokio::test]
async fn a_page_drawn_here_is_counted_under_its_route() {
    let site = start().await;
    site.ask(&format!("GET /es/privacy?from=mail HTTP/1.1\r\n{END}")).await;
    let seen = site_api::metrics::snapshot([0; 4]);
    let routes: Vec<_> = seen["routes"].as_array().unwrap().iter().map(|row| row["route"].clone()).collect();
    assert!(routes.iter().any(|route| route == "/privacy"), "{routes:?}");
    assert!(!routes.iter().any(|route| route.as_str().is_some_and(|r| r.contains("es") || r.contains('?'))));
}

#[tokio::test]
async fn a_page_that_panics_is_answered_and_counted() {
    let answer = counted(&Method::GET, "/breaks", async { panic!("on purpose") }).await.unwrap();
    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let seen = site_api::metrics::snapshot([0; 4]);
    assert!(seen["errors"].as_array().unwrap().iter().any(|error| error["route"] == "GET /breaks"));
}
