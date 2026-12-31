//! A page sent in two parts: its frame at once, and the page when it is drawn.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use bytes::Bytes;
use hyper::body::{Body, Frame};

pub struct Late {
    first: Option<Bytes>,
    rest: Option<Pin<Box<dyn Future<Output = Bytes> + Send>>>,
    /// Or a stream of the API, which goes on until it ends itself.
    events: Option<site_api::stream::Body>,
}

impl Late {
    pub fn new(first: Bytes, rest: impl Future<Output = Bytes> + Send + 'static) -> Self {
        Self { first: Some(first), rest: Some(Box::pin(rest)), events: None }
    }

    pub fn events(events: site_api::stream::Body) -> Self {
        Self { first: None, rest: None, events: Some(events) }
    }
}

impl Body for Late {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if let Some(first) = self.first.take() {
            return Poll::Ready(Some(Ok(Frame::data(first))));
        }
        if let Some(events) = self.events.as_mut() {
            return Pin::new(events).poll_frame(cx);
        }
        let Some(rest) = self.rest.as_mut() else { return Poll::Ready(None) };
        let html = ready!(rest.as_mut().poll(cx));
        self.rest = None;
        Poll::Ready(Some(Ok(Frame::data(html))))
    }

    fn is_end_stream(&self) -> bool {
        self.rest.is_none() && self.events.is_none()
    }
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    #[tokio::test]
    async fn the_first_part_does_not_wait_for_the_second() {
        let (send, told) = tokio::sync::oneshot::channel();
        let mut late = Late::new("a".into(), async { told.await.unwrap() });
        assert_eq!(late.frame().await.unwrap().unwrap().into_data().unwrap(), "a");
        send.send(Bytes::from("b")).unwrap();
        assert_eq!(late.frame().await.unwrap().unwrap().into_data().unwrap(), "b");
        assert!(late.frame().await.is_none());
    }
}
