//! What an endpoint answers.

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use serde::Serialize;

use crate::fail::Fail;
use crate::js;

#[derive(Clone, Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
    /// An answer that goes on (`stream::open`), and then `body` is empty.
    pub stream: Option<crate::stream::Stream>,
}

#[derive(Serialize)]
struct Refusal<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'a str>,
}

impl Reply {
    /// `Response.json(value)`.
    pub fn json<T: Serialize + ?Sized>(value: &T) -> Result<Reply, Fail> {
        let mut reply = Reply {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: js::stringify(value)?.into(),
            stream: None,
        };
        reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(reply)
    }

    /// A status and nothing else, for headers and a body of its own.
    pub fn empty(status: u16) -> Reply {
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        Reply { status, headers: HeaderMap::new(), body: Bytes::new(), stream: None }
    }

    /// `Response.json({ error }, { status })`.
    pub fn error(status: u16, error: &str) -> Reply {
        Self::refusal(status, error, None)
    }

    /// `Response.json(refusalBody(code), { status })`: the sentence and its code (`lib/errors/codes.ts`).
    pub fn code(status: u16, code: &str, text: &str) -> Reply {
        Self::refusal(status, text, Some(code))
    }

    fn refusal(status: u16, error: &str, code: Option<&str>) -> Reply {
        let body = js::stringify(&Refusal { error, code }).unwrap_or_default();
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut reply = Reply { status, headers: HeaderMap::new(), body: body.into(), stream: None };
        reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
        reply
    }

    pub fn status(mut self, status: StatusCode) -> Reply {
        self.status = status;
        self
    }

    /// Sets a header in place of any it has. A value that is no header's is left out.
    pub fn header(mut self, name: HeaderName, value: &str) -> Reply {
        if let Ok(value) = HeaderValue::from_str(value) {
            self.headers.insert(name, value);
        }
        self
    }
}

/// What an endpoint may return: a value for JSON, or a whole reply.
pub trait Answer {
    fn reply(self) -> Result<Reply, Fail>;
}

impl Answer for Reply {
    fn reply(self) -> Result<Reply, Fail> {
        Ok(self)
    }
}

/// A value, sent as JSON with a 200.
pub struct Json<T>(pub T);

impl<T: Serialize> Answer for Json<T> {
    fn reply(self) -> Result<Reply, Fail> {
        Reply::json(&self.0)
    }
}
