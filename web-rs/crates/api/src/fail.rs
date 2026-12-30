//! Why an endpoint did not give its answer.

use std::fmt;
use std::sync::Arc;

use crate::reply::Reply;

/// `?` turns a failed query into the 500 that Node's wrapper makes of it: the reader is told nothing but that, and the
/// log is told why.
#[derive(Clone, Debug)]
pub enum Fail {
    /// Said on purpose, with its own status: where Node's handler returns a `Response`.
    Refused(Box<Reply>),
    /// The same where Node's handler throws an `AppError`. With an `Idempotency-Key` a retry then does the work again,
    /// where a `Refused` is told once more what it was told.
    Thrown(Box<Reply>),
    Broke(Arc<Broke>),
    /// This one is Node's to answer: a case of a `GET` that Rust does not have. The request goes on as if Rust had no such
    /// endpoint, so say it before anything is counted or written. A write has been read by then and gets a 500.
    Node,
}

#[derive(Debug)]
pub struct Broke {
    pub why: String,
    /// The database's code for it, such as `23505`: a row with that key is there already.
    pub sqlstate: Option<String>,
}

impl Fail {
    /// `throw new AppError(code)`: the sentence and status of `lib/errors/codes.ts`.
    pub fn thrown(status: u16, code: &str, text: &str) -> Fail {
        Fail::Thrown(Box::new(Reply::code(status, code, text)))
    }

    pub fn broke(why: impl fmt::Display) -> Fail {
        Fail::Broke(Arc::new(Broke { why: why.to_string(), sqlstate: None }))
    }

    /// The write met a row with the same key (Prisma's `P2002`, which the TypeScript code asks for).
    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Fail::Broke(broke) if broke.sqlstate.as_deref() == Some("23505"))
    }
}

impl From<Reply> for Fail {
    fn from(reply: Reply) -> Fail {
        Fail::Refused(Box::new(reply))
    }
}

impl From<tokio_postgres::Error> for Fail {
    fn from(error: tokio_postgres::Error) -> Fail {
        // The driver's own text is "db error"; what happened is in its source. A constraint's name helps, the row's
        // values (`detail`) may be somebody's address and stay out of the log.
        let why = match error.as_db_error() {
            Some(db) => match db.constraint() {
                Some(constraint) => format!("{} ({constraint})", db.message()),
                None => db.message().to_owned(),
            },
            None => match std::error::Error::source(&error) {
                Some(source) => format!("{error}: {source}"),
                None => error.to_string(),
            },
        };
        Fail::Broke(Arc::new(Broke { why, sqlstate: error.code().map(|code| code.code().to_owned()) }))
    }
}

impl From<serde_json::Error> for Fail {
    fn from(error: serde_json::Error) -> Fail {
        Fail::broke(error)
    }
}
