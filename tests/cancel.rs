//! Public API tests for cancellation.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use choreograph::{CancellationToken, Error, Retry, Step};

mod common;
use common::DropGuard;

#[tokio::test]
async fn a_cancelled_token_stops_before_the_step_runs() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let runs = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&runs);
    let step = Step::new("never", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            Ok::<_, Error>(())
        }
    });

    let error = step.run_with(&cancel).await.unwrap_err();
    assert!(error.is_cancelled());
    assert_eq!(runs.load(Ordering::Relaxed), 0);
}

#[tokio::test(start_paused = true)]
async fn cancelling_stops_a_running_step() {
    let cancel = CancellationToken::new();
    let runs = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&runs);
    let step = Step::new("slow", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_secs(60)).await;
            Ok::<_, Error>(())
        }
    });

    let task_cancel = cancel.clone();
    let task = tokio::spawn(async move { step.run_with(&task_cancel).await });
    tokio::task::yield_now().await;
    assert_eq!(runs.load(Ordering::Relaxed), 1);
    cancel.cancel();

    assert!(task.await.unwrap().unwrap_err().is_cancelled());
}

#[tokio::test(start_paused = true)]
async fn cancellation_drops_the_step_future() {
    let cancel = CancellationToken::new();
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let step = Step::new("slow", move || {
        let guard = DropGuard::new(Arc::clone(&flag));
        async move {
            let _guard = guard;
            tokio::time::sleep(Duration::from_secs(60)).await;
            Ok::<_, Error>(())
        }
    });

    let task_cancel = cancel.clone();
    let task = tokio::spawn(async move { step.run_with(&task_cancel).await });
    tokio::task::yield_now().await;
    cancel.cancel();

    assert!(task.await.unwrap().unwrap_err().is_cancelled());
    assert!(dropped.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
async fn cancellation_during_retry_backoff_stops_the_loop() {
    let cancel = CancellationToken::new();
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let step = Step::new("flaky", move || {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::Relaxed);
            Err::<(), _>(Error::message("boom"))
        }
    })
    .retry(Retry::new(3).with_delay(std::time::Duration::from_secs(10)));

    let task_cancel = cancel.clone();
    let task = tokio::spawn(async move { step.run_with(&task_cancel).await });
    tokio::task::yield_now().await;
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
    cancel.cancel();

    assert!(task.await.unwrap().unwrap_err().is_cancelled());
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
}
