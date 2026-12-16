//! Public API tests for timeouts.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use choreograph::{Error, Retry, Step};

mod common;
use common::DropGuard;

#[tokio::test(start_paused = true)]
async fn a_slow_step_times_out() {
    let step = Step::new("slow", || async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        Ok::<_, Error>(())
    })
    .timeout(Duration::from_secs(1));

    let error = step.run().await.unwrap_err();
    assert!(error.is_timeout());
    assert_eq!(error.step(), Some("slow"));
    assert_eq!(error.to_string(), "step `slow` timed out after 1s");
}

#[tokio::test(start_paused = true)]
async fn a_fast_step_finishes_before_its_timeout() {
    let step = Step::new("fast", || async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        Ok::<_, Error>(42)
    })
    .timeout(Duration::from_secs(1));

    assert_eq!(step.run().await.unwrap(), 42);
}

#[tokio::test(start_paused = true)]
async fn timeout_inside_retry_is_per_attempt() {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("slow then fast", move || {
        let counter = Arc::clone(&counter);
        async move {
            if counter.fetch_add(1, Ordering::Relaxed) == 0 {
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
            Ok::<_, Error>(9)
        }
    })
    .timeout(Duration::from_secs(1))
    .retry(Retry::new(2));

    assert_eq!(step.run().await.unwrap(), 9);
    assert_eq!(attempts.load(Ordering::Relaxed), 2);
}

#[tokio::test(start_paused = true)]
async fn retry_inside_timeout_limits_the_total_time() {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("slow", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_millis(700)).await;
            Err::<(), _>(Error::message("too slow"))
        }
    })
    .retry(Retry::new(5))
    .timeout(Duration::from_secs(1));

    let error = step.run().await.unwrap_err();
    assert!(error.is_timeout());
    assert!(!error.is_retry_exhausted());
    assert_eq!(attempts.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn timeout_drops_the_inner_future() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let step = Step::new("slow", move || {
        let guard = DropGuard::new(Arc::clone(&flag));
        async move {
            let _guard = guard;
            tokio::time::sleep(Duration::from_secs(60)).await;
            Ok::<_, Error>(())
        }
    })
    .timeout(Duration::from_millis(10));

    assert!(step.run().await.unwrap_err().is_timeout());
    assert!(dropped.load(Ordering::SeqCst));
}
