//! Typed, in-process async workflows on [`tokio`].
//!
//! `choreograph` is a small library for building complicated async jobs
//! without a server. A [`Step`] is a lazy async computation; steps compose
//! with [`Step::then`] and [`Step::map`], fan out and fan in with [`join`],
//! [`join_all`] and [`for_each`], and gain retries, timeouts and cancellation
//! through [`Step::retry`], [`Step::timeout`] and [`CancellationToken`].
//!
//! Because the pieces are typed values rather than a runtime graph, the
//! compiler checks every edge: a step that needs an earlier step's output
//! cannot start until that output exists, and the output's type is known.
//!
//! # Examples
//!
//! ```
//! use std::time::Duration;
//!
//! use choreograph::{CancellationToken, Error, Retry, Step, for_each, join};
//!
//! # #[tokio::main]
//! # async fn main() -> Result<(), Error> {
//! let fetch = Step::value("seed", 1_u32)
//!     .then("double", |n| async move { Ok(n * 2) })
//!     .retry(Retry::new(3).with_delay(Duration::from_millis(10)))
//!     .timeout(Duration::from_secs(1));
//! let other = Step::value("other", 3_u32);
//!
//! let doubled = for_each([1_u32, 2], 2, |n| {
//!     Step::new("double one", move || async move { Ok(n * 2) })
//! });
//!
//! let workflow = join((join((fetch, other)).map(|(a, b)| a + b), doubled))
//!     .map(|(sum, doubled)| (sum, doubled));
//!
//! let cancel = CancellationToken::new();
//! assert_eq!(workflow.run_with(&cancel).await?, (5, vec![2, 4]));
//! # Ok(())
//! # }
//! ```
//!
//! # Status
//!
//! `0.0.x`: the API is still taking shape and may change in any release.
//! Durability and checkpointing are not implemented yet; everything runs in
//! this process.

mod combinators;
mod error;
mod retry;
mod step;

pub use combinators::{Join, for_each, join, join_all};
pub use error::{BoxError, Error, Result};
pub use retry::Retry;
pub use step::Step;
pub use tokio_util::sync::CancellationToken;
