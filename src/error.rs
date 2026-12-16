//! Errors returned by a workflow.

use std::{fmt, time::Duration};

/// A boxed, thread-safe error returned by a step or its surroundings.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A workflow error.
///
/// Errors name the step that produced them where there is one. Use
/// [`Error::is_cancelled`], [`Error::is_timeout`] and
/// [`Error::is_retry_exhausted`] to match the common cases.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The workflow was cancelled through its [`CancellationToken`].
    ///
    /// [`CancellationToken`]: crate::CancellationToken
    #[error("workflow cancelled")]
    Cancelled,

    /// A step returned an error.
    #[error("step `{step}` failed: {source}")]
    Step {
        /// The name of the step that failed.
        step: String,
        /// The error the step returned.
        #[source]
        source: BoxError,
    },

    /// A step exceeded its timeout and was dropped.
    #[error("step `{step}` timed out after {after:?}")]
    Timeout {
        /// The name of the step that timed out.
        step: String,
        /// The timeout that elapsed.
        after: Duration,
    },

    /// A step failed on every retry attempt.
    #[error("step `{step}` failed after {attempts} attempt(s): {source}")]
    RetryExhausted {
        /// The name of the step that was retried.
        step: String,
        /// Total attempts made, including the first.
        attempts: u32,
        /// The error from the final attempt.
        #[source]
        source: BoxError,
    },

    /// An error from outside a named step, or from a panicking spawned task.
    #[error(transparent)]
    Other(#[from] BoxError),
}

/// The result type used throughout `choreograph`.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Wraps any error as an [`Error::Other`].
    ///
    /// ```
    /// use choreograph::Error;
    ///
    /// let error = Error::other(std::io::Error::other("no file"));
    /// assert!(error.to_string().contains("no file"));
    /// ```
    pub fn other<E>(error: E) -> Self
    where
        E: Into<BoxError>,
    {
        Self::Other(error.into())
    }

    /// Builds an error from a plain message.
    ///
    /// ```
    /// use choreograph::Error;
    ///
    /// let error = Error::message("missing input");
    /// assert_eq!(error.to_string(), "missing input");
    /// ```
    pub fn message(message: impl Into<String>) -> Self {
        Self::Other(Box::new(Message(message.into())))
    }

    /// Returns whether this error is [`Error::Cancelled`].
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    /// Returns whether this error is [`Error::Timeout`].
    pub fn is_timeout(&self) -> bool {
        matches!(self, Self::Timeout { .. })
    }

    /// Returns whether this error is [`Error::RetryExhausted`].
    pub fn is_retry_exhausted(&self) -> bool {
        matches!(self, Self::RetryExhausted { .. })
    }

    /// Returns the name of the step that produced this error, if any.
    pub fn step(&self) -> Option<&str> {
        match self {
            Self::Step { step, .. }
            | Self::Timeout { step, .. }
            | Self::RetryExhausted { step, .. } => Some(step),
            Self::Cancelled | Self::Other(_) => None,
        }
    }

    /// Returns the number of attempts made by a retried step, if it was
    /// [`Error::RetryExhausted`].
    pub fn attempts(&self) -> Option<u32> {
        match self {
            Self::RetryExhausted { attempts, .. } => Some(*attempts),
            _ => None,
        }
    }

    /// Gives an error the name of the step it came from, unless it already
    /// has one.
    pub(crate) fn in_step(self, name: &str) -> Self {
        match self {
            Self::Other(source) => Self::Step {
                step: name.to_owned(),
                source,
            },
            other => other,
        }
    }
}

#[derive(Debug)]
struct Message(String);

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Message {}
