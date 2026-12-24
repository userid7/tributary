pub mod markdown;
use std::borrow::Cow;
use std::fmt;

pub mod attachments;
pub mod audit;
pub mod auth;
pub mod comments;
pub mod diff;
pub mod export;
pub mod groups;
pub mod notify;
pub mod page_download;
pub mod pages;
pub mod search;
#[cfg(test)]
mod search_bench;
pub mod sections;
pub mod spaces;
pub mod templates;
pub mod tickets;
pub mod tokens;
pub mod users;
pub mod welcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpaceId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommentId(pub i64);

#[allow(dead_code)]
#[derive(Debug)]
pub enum Error {
    NotFound,
    Forbidden,
    /// The caller has a role in the space but not a high enough one: 403. Only used once
    /// the space is visible to them, so it never reveals a space they cannot see.
    RoleTooLow,
    /// No valid session. The API answers 401 so the client shows Login.
    Unauthenticated,
    /// Logged in with a temporary password: only change-my-password and log-out work.
    PasswordChangeRequired,
    Conflict {
        current: u32,
    },
    /// Malformed or empty request payload: 400.
    BadRequest(Cow<'static, str>),
    /// Request payload exceeds size limit: 413.
    PayloadTooLarge(&'static str),
    Invalid(&'static str),
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound => write!(f, "not found"),
            Error::Forbidden => write!(f, "forbidden"),
            Error::RoleTooLow => write!(f, "your role does not allow this"),
            Error::Unauthenticated => write!(f, "not logged in"),
            Error::PasswordChangeRequired => write!(f, "password change required"),
            Error::Conflict { current } => write!(f, "conflict: current version is {current}"),
            Error::BadRequest(msg) => write!(f, "bad request: {msg}"),
            Error::PayloadTooLarge(msg) => write!(f, "payload too large: {msg}"),
            Error::Invalid(msg) => write!(f, "invalid: {msg}"),
            Error::Storage(err) => write!(f, "storage error: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Storage(err) => Some(err.as_ref()),
            _ => None,
        }
    }
}
