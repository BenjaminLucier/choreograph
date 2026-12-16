//! Public API tests for retries.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use choreograph::{Error, Retry, Step};

#[tokio::test]
async fn retries_until_a_step_succeeds() {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("flaky", move || {
        let counter = Arc::clone(&counter);
        async move {
            if counter.fetch_add(1, Ordering::Relaxed) < 2 {
                Err(Error::message("not yet"))
            } else {
                Ok(7)
            }
        }
    })
    .retry(Retry::new(3));

    assert_eq!(step.run().await.unwrap(), 7);
    assert_eq!(attempts.load(Ordering::Relaxed), 3);
}

#[tokio::test]
async fn exhausted_retries_report_the_attempts_and_source() {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("flaky", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            Err::<(), _>(Error::message("still failing"))
        }
    })
    .retry(Retry::new(3));

    let error = step.run().await.unwrap_err();
    assert!(error.is_retry_exhausted());
    assert_eq!(error.attempts(), Some(3));
    assert_eq!(error.step(), Some("flaky"));
    assert!(error.to_string().contains("still failing"));
    assert_eq!(attempts.load(Ordering::Relaxed), 3);
}

#[tokio::test]
async fn cancellation_is_not_retried() {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("stop", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            Err::<(), _>(Error::Cancelled)
        }
    })
    .retry(Retry::new(3));

    let error = step.run().await.unwrap_err();
    assert!(error.is_cancelled());
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn a_single_attempt_policy_leaves_the_error_unchanged() {
    let step =
        Step::new("flaky", || async { Err::<(), _>(Error::message("boom")) }).retry(Retry::new(1));

    let error = step.run().await.unwrap_err();
    assert!(!error.is_retry_exhausted());
    assert_eq!(error.step(), Some("flaky"));
    assert_eq!(error.attempts(), None);
    assert_eq!(error.to_string(), "step `flaky` failed: boom");
}

#[tokio::test(start_paused = true)]
async fn backoff_delays_between_attempts() {
    let start = tokio::time::Instant::now();
    let step = Step::new("flaky", || async { Err::<(), _>(Error::message("boom")) }).retry(
        Retry::new(3)
            .with_delay(std::time::Duration::from_millis(100))
            .with_max_delay(std::time::Duration::from_millis(250)),
    );

    assert!(step.run().await.unwrap_err().is_retry_exhausted());
    assert_eq!(start.elapsed(), std::time::Duration::from_millis(300));
}
