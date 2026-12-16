//! The composable step type.

use std::{fmt, future::Future, pin::Pin, sync::Arc, time::Duration};

use tokio_util::sync::CancellationToken;

use crate::{Error, Result, Retry};

pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'static>>;

type Factory<T> = Arc<dyn Fn() -> BoxFuture<T> + Send + Sync + 'static>;

/// A lazy, reusable asynchronous workflow step.
///
/// A `Step<T>` is a recipe for a future that resolves to `T`. Building steps
/// does nothing; [`Step::run`] or [`Step::run_with`] runs them. Steps are cheap
/// to clone and clone the same recipe, so a branch can be run more than once
/// or moved into a task.
///
/// Steps compose into a typed workflow, which is a directed acyclic graph of
/// work: [`Step::then`] and [`Step::map`] sequence steps, [`join`] and
/// [`join_all`] fan out and fan in, and [`for_each`] runs one step per item
/// with a concurrency limit. [`Step::retry`] and [`Step::timeout`] wrap a
/// whole step or a branch of it.
///
/// [`join`]: crate::join
/// [`join_all`]: crate::join_all
/// [`for_each`]: crate::for_each
///
/// # Examples
///
/// ```
/// use choreograph::{Error, Step};
///
/// # #[tokio::main]
/// # async fn main() -> Result<(), Error> {
/// let step = Step::new("add", || async { Ok::<_, Error>(1 + 1) });
/// assert_eq!(step.run().await?, 2);
/// # Ok(())
/// # }
/// ```
pub struct Step<T> {
    name: String,
    func: Factory<T>,
}

impl<T> Clone for Step<T> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            func: Arc::clone(&self.func),
        }
    }
}

impl<T> fmt::Debug for Step<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Step")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<T> Step<T> {
    /// The step's name, used in errors and timeouts.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn call(&self) -> BoxFuture<T> {
        (self.func)()
    }
}

impl<T: Send + 'static> Step<T> {
    /// Creates a step from an async factory.
    ///
    /// The factory is called once per run (and once per retry attempt), so it
    /// should return a fresh future each time. Its name is attached to errors
    /// that don't already carry a step name.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let step = Step::new("fetch", || async {
    ///     tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    ///     Ok::<_, Error>("response")
    /// });
    /// assert_eq!(step.run().await?, "response");
    /// # Ok(())
    /// # }
    /// ```
    pub fn new<F, Fut>(name: impl Into<String>, f: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T>> + Send + 'static,
    {
        let name = name.into();
        let step_name = name.clone();
        Self {
            name,
            func: Arc::new(move || {
                let future = f();
                let step_name = step_name.clone();
                Box::pin(async move { future.await.map_err(|error| error.in_step(&step_name)) })
            }),
        }
    }

    /// Creates a step that immediately returns a value.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// assert_eq!(Step::value("answer", 42).run().await?, 42);
    /// # Ok(())
    /// # }
    /// ```
    pub fn value(name: impl Into<String>, value: T) -> Self
    where
        T: Clone + Sync,
    {
        Self::new(name, move || {
            let value = value.clone();
            async move { Ok(value) }
        })
    }

    /// Transforms a step's output without creating a new error boundary.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let step = Step::value("number", 2).map(|n| n * 3);
    /// assert_eq!(step.run().await?, 6);
    /// # Ok(())
    /// # }
    /// ```
    pub fn map<U, F>(self, f: F) -> Step<U>
    where
        U: Send + 'static,
        F: Fn(T) -> U + Send + Sync + 'static,
    {
        let name = self.name;
        let inner = self.func;
        let f = Arc::new(f);
        Step {
            name,
            func: Arc::new(move || {
                let future = inner();
                let f = Arc::clone(&f);
                Box::pin(async move { Ok(f(future.await?)) })
            }),
        }
    }

    /// Chains an async continuation after this step.
    ///
    /// The continuation gets the output of this step and its errors are
    /// labelled with `name`.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let step = Step::value("number", 2).then("double", |n| async move { Ok(n * 2) });
    /// assert_eq!(step.run().await?, 4);
    /// # Ok(())
    /// # }
    /// ```
    pub fn then<U, F, Fut>(self, name: impl Into<String>, f: F) -> Step<U>
    where
        U: Send + 'static,
        F: Fn(T) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<U>> + Send + 'static,
    {
        let name = name.into();
        let step_name = name.clone();
        let inner = self.func;
        let f = Arc::new(f);
        Step {
            name,
            func: Arc::new(move || {
                let future = inner();
                let f = Arc::clone(&f);
                let step_name = step_name.clone();
                Box::pin(async move {
                    let value = future.await?;
                    f(value).await.map_err(|error| error.in_step(&step_name))
                })
            }),
        }
    }

    /// Chains another step after this one, choosing it from the output.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let step = Step::value("number", 2).and_then(|n| Step::value("double", n * 2));
    /// assert_eq!(step.run().await?, 4);
    /// # Ok(())
    /// # }
    /// ```
    pub fn and_then<U, F>(self, f: F) -> Step<U>
    where
        U: Send + 'static,
        F: Fn(T) -> Step<U> + Send + Sync + 'static,
    {
        let name = self.name;
        let inner = self.func;
        let f = Arc::new(f);
        Step {
            name,
            func: Arc::new(move || {
                let future = inner();
                let f = Arc::clone(&f);
                Box::pin(async move {
                    let value = future.await?;
                    f(value).call().await
                })
            }),
        }
    }

    /// Retries this step when it fails, according to `policy`.
    ///
    /// Cancellation is never retried. A policy with one attempt leaves the
    /// step unchanged. If every attempt fails, the error is
    /// [`Error::RetryExhausted`] with the last error as its source.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::{
    ///     Arc,
    ///     atomic::{AtomicU32, Ordering},
    /// };
    ///
    /// use choreograph::{Error, Retry, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let attempts = Arc::new(AtomicU32::new(0));
    /// let counter = Arc::clone(&attempts);
    /// let step = Step::new("flaky", move || {
    ///     let counter = Arc::clone(&counter);
    ///     async move {
    ///         if counter.fetch_add(1, Ordering::Relaxed) == 0 {
    ///             Err(Error::message("first attempt fails"))
    ///         } else {
    ///             Ok(7)
    ///         }
    ///     }
    /// })
    /// .retry(Retry::new(3));
    /// assert_eq!(step.run().await?, 7);
    /// assert_eq!(attempts.load(Ordering::Relaxed), 2);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn retry(self, policy: Retry) -> Self {
        if policy.max_attempts() <= 1 {
            return self;
        }
        let name = self.name;
        let step_name = name.clone();
        let inner = self.func;
        Self {
            name,
            func: Arc::new(move || {
                let inner = Arc::clone(&inner);
                let step_name = step_name.clone();
                Box::pin(async move {
                    let mut attempt = 1;
                    loop {
                        match inner().await {
                            Ok(value) => return Ok(value),
                            Err(error) if error.is_cancelled() => return Err(error),
                            Err(error) if attempt >= policy.max_attempts() => {
                                return Err(Error::RetryExhausted {
                                    step: step_name,
                                    attempts: policy.max_attempts(),
                                    source: Box::new(error),
                                });
                            }
                            Err(_) => {
                                let delay = policy.delay_for(attempt - 1);
                                if !delay.is_zero() {
                                    tokio::time::sleep(delay).await;
                                }
                                attempt += 1;
                            }
                        }
                    }
                })
            }),
        }
    }

    /// Fails this step with [`Error::Timeout`] if it takes longer than
    /// `after`.
    ///
    /// The inner future is dropped when the timeout fires. Put `.timeout`
    /// inside `.retry` to time out each attempt, or outside it to time out the
    /// whole retry loop.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let slow = Step::new("slow", || async {
    ///     tokio::time::sleep(Duration::from_secs(60)).await;
    ///     Ok::<_, Error>(())
    /// })
    /// .timeout(Duration::from_millis(1));
    /// assert!(slow.run().await.unwrap_err().is_timeout());
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn timeout(self, after: Duration) -> Self {
        let name = self.name;
        let step_name = name.clone();
        let inner = self.func;
        Self {
            name,
            func: Arc::new(move || {
                let future = inner();
                let step_name = step_name.clone();
                Box::pin(async move {
                    match tokio::time::timeout(after, future).await {
                        Ok(result) => result,
                        Err(_) => Err(Error::Timeout {
                            step: step_name,
                            after,
                        }),
                    }
                })
            }),
        }
    }

    /// Runs the step without a cancellation token.
    ///
    /// # Errors
    ///
    /// Returns the step's error, or [`Error::RetryExhausted`] or
    /// [`Error::Timeout`] if a wrapper around it failed.
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let step = Step::value("answer", 42);
    /// assert_eq!(step.run().await?, 42);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn run(&self) -> Result<T> {
        let cancel = CancellationToken::new();
        self.run_with(&cancel).await
    }

    /// Runs the step, dropping it and returning [`Error::Cancelled`] if
    /// `cancel` is cancelled first.
    ///
    /// Cancellation is cooperative at await points: dropping the future stops
    /// all work inside it, including parallel work started by [`join`],
    /// [`join_all`] and [`for_each`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Cancelled`] if `cancel` is cancelled before the step
    /// finishes, or the step's own error otherwise.
    ///
    /// [`join`]: crate::join
    /// [`join_all`]: crate::join_all
    /// [`for_each`]: crate::for_each
    ///
    /// # Examples
    ///
    /// ```
    /// use choreograph::{CancellationToken, Error, Step};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Error> {
    /// let cancel = CancellationToken::new();
    /// cancel.cancel();
    /// let error = Step::value("answer", 42).run_with(&cancel).await.unwrap_err();
    /// assert!(error.is_cancelled());
    /// # Ok(())
    /// # }
    /// ```
    pub async fn run_with(&self, cancel: &CancellationToken) -> Result<T> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let future = self.call();
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(Error::Cancelled),
            result = future => result,
        }
    }
}
