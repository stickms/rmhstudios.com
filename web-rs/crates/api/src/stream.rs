//! An answer that goes on: Server-Sent Events, or words as a model says them. The endpoint writes an ordinary loop and
//! sends; when the reader leaves, the session ends, the time is up or the server stops, the loop is dropped wherever it
//! waits, and with it everything it listened to.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use bytes::Bytes;
use http::{Response, header};
use http_body::Frame;
use serde::Serialize;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::endpoint::Ctx;
use crate::js::At;
use crate::reply::Reply;

/// How much may wait for a slow reader. One who is further behind is cut off and comes back.
const WAITING: usize = 512;

/// Cancelled when the server stops.
static ENDING: LazyLock<CancellationToken> = LazyLock::new(CancellationToken::new);

/// Ends every stream, so that a stop does not wait for readers who would stay for half an hour.
pub fn close_all() {
    ENDING.cancel();
}

/// A file on its way from the store: `head` has the status and the headers, `Content-Length` among them. It is read
/// only as fast as the reader takes it, and ends when they leave.
pub fn file(head: Reply, body: crate::storage::ObjectBody) -> Reply {
    use http_body_util::BodyExt;
    match body {
        crate::storage::ObjectBody::Whole(body) => Reply { body, ..head },
        crate::storage::ObjectBody::Coming(mut body) => {
            let (sender, receiver) = mpsc::channel(2);
            tokio::spawn(async move {
                // A store that goes quiet, or a reader who takes nothing for this long, ends it.
                let patience = Duration::from_secs(120);
                while let Ok(Some(Ok(frame))) = tokio::time::timeout(patience, body.frame()).await {
                    let Ok(data) = frame.into_data() else { continue };
                    if !matches!(tokio::time::timeout(patience, sender.send(data)).await, Ok(Ok(()))) {
                        break;
                    }
                }
            });
            // Cut short, the length in the head says so: the reader sees a broken transfer and not a whole file.
            Reply { stream: Some(Stream(Arc::new(Mutex::new(Some(Body(receiver)))))), ..head }
        }
    }
}

/// The writing end.
#[derive(Clone)]
pub struct Events {
    sender: mpsc::Sender<Bytes>,
    cut: CancellationToken,
}

impl Events {
    /// Sends `text` as it is. False once nobody reads.
    pub fn raw(&self, text: impl Into<Bytes>) -> bool {
        match self.sender.try_send(text.into()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Closed(_)) => false,
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.cut.cancel();
                false
            }
        }
    }

    /// `event: {name}\ndata: {data}\n\n`.
    pub fn event(&self, name: &str, data: &str) -> bool {
        self.raw(format!("event: {name}\ndata: {data}\n\n"))
    }

    /// An event with a value as JSON.
    pub fn json<T: Serialize + ?Sized>(&self, name: &str, value: &T) -> bool {
        crate::js::stringify(value).is_ok_and(|data| self.event(name, &String::from_utf8_lossy(&data)))
    }

    /// `data: {json}\n\n`, an event without a name.
    pub fn data<T: Serialize + ?Sized>(&self, value: &T) -> bool {
        crate::js::stringify(value).is_ok_and(|data| self.raw(format!("data: {}\n\n", String::from_utf8_lossy(&data))))
    }

    /// `: {text}\n\n`, which `EventSource` ignores and which keeps proxies from closing the line.
    pub fn comment(&self, text: &str) -> bool {
        self.raw(format!(": {text}\n\n"))
    }
}

/// The reading end, as the server writes it out.
pub struct Body(mpsc::Receiver<Bytes>);

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(ready!(self.0.poll_recv(cx)).map(|data| Ok(Frame::data(data))))
    }
}

/// A `Body` on its way from the endpoint to the server, through a reply that may be copied.
#[derive(Clone)]
pub struct Stream(Arc<Mutex<Option<Body>>>);

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream")
    }
}

impl Stream {
    pub(crate) fn take(&self) -> Option<Body> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The stream of a response of `Api::answer`, which its body then is.
pub fn take<B>(response: &mut Response<B>) -> Option<Body> {
    response.extensions_mut().remove::<Stream>()?.take()
}

fn reply(receiver: mpsc::Receiver<Bytes>) -> Reply {
    let mut reply = Reply::empty(200)
        .header(header::CONTENT_TYPE, "text/event-stream")
        .header(header::CACHE_CONTROL, "no-cache, no-transform")
        .header(header::CONNECTION, "keep-alive")
        .header(http::HeaderName::from_static("x-accel-buffering"), "no");
    reply.stream = Some(Stream(Arc::new(Mutex::new(Some(Body(receiver))))));
    reply
}

/// Half an hour and up to five minutes more, so that many readers do not all come back at once.
pub fn about_half_an_hour() -> Duration {
    let mut byte = [0u8; 2];
    let _ = getrandom::fill(&mut byte);
    Duration::from_secs(30 * 60 + u64::from(u16::from_le_bytes(byte)) % 300)
}

/// A stream that `run` writes. It ends when `run` does, when the reader leaves, after `lifetime`, when the reader's
/// session runs out, and when the server stops. `run` is dropped at whatever it awaits then.
pub fn open<F>(ctx: &Ctx, lifetime: Option<Duration>, run: impl FnOnce(Events) -> F) -> Reply
where
    F: Future<Output = ()> + Send + 'static,
{
    let session = ctx
        .known
        .as_ref()
        .map(|known| Duration::from_millis(u64::try_from(known.session.expires_at.0 - At::now().0).unwrap_or(0)));
    let lifetime = [lifetime, session].into_iter().flatten().min();
    let (sender, receiver) = mpsc::channel(WAITING);
    let cut = CancellationToken::new();
    let work = run(Events { sender: sender.clone(), cut: cut.clone() });
    tokio::spawn(async move {
        let time = async {
            match lifetime {
                Some(lifetime) => tokio::time::sleep(lifetime).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = work => {}
            () = sender.closed() => {}
            () = cut.cancelled() => {}
            () = ENDING.cancelled() => {}
            () = time => {}
        }
    });
    reply(receiver)
}

/// The same for work that goes on to its end though nobody reads any more, such as a page that is made and saved as it
/// is shown. Sending then returns false.
pub fn open_to_the_end<F>(run: impl FnOnce(Events) -> F) -> Reply
where
    F: Future<Output = ()> + Send + 'static,
{
    let (sender, receiver) = mpsc::channel(WAITING);
    crate::WORK.spawn(run(Events { sender, cut: CancellationToken::new() }));
    reply(receiver)
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    async fn next(body: &mut Body) -> Option<Bytes> {
        body.frame().await.map(|frame| frame.unwrap().into_data().unwrap())
    }

    #[tokio::test]
    async fn what_is_sent_arrives_and_the_work_ends_with_the_reader() {
        let (done, ended) = tokio::sync::oneshot::channel::<()>();
        let reply = open_to_the_end(|events| async move {
            events.event("a", "{}");
            events.comment("ping");
            let _done = done;
        });
        let mut body = reply.stream.unwrap().take().unwrap();
        assert_eq!(next(&mut body).await.unwrap(), "event: a\ndata: {}\n\n");
        assert_eq!(next(&mut body).await.unwrap(), ": ping\n\n");
        assert_eq!(next(&mut body).await, None);
        assert!(ended.await.is_err());
    }
}
