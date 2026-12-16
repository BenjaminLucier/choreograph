//! Public API tests for composing steps.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use choreograph::{Error, Step};

fn assert_send<T: Send>(_value: T) {}

fn assert_send_sync<T: Send + Sync>() {}

#[tokio::test]
async fn map_then_and_then_chain_the_outputs() {
    let step = Step::value("number", 2_u32)
        .map(|n| n * 3)
        .then("add one", |n| async move { Ok(n + 1) });
    assert_eq!(step.name(), "add one");

    let step = step.and_then(|n| Step::value("to string", n.to_string()));
    assert_eq!(step.run().await.unwrap(), "7");
    assert_eq!(step.name(), "add one");
}

#[tokio::test]
async fn a_step_can_be_run_more_than_once() {
    let runs = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&runs);
    let step = Step::new("count", move || {
        let counter = Arc::clone(&counter);
        async move { Ok(counter.fetch_add(1, Ordering::Relaxed)) }
    });

    assert_eq!(step.run().await.unwrap(), 0);
    assert_eq!(step.run().await.unwrap(), 1);
    assert_eq!(runs.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn cloned_steps_run_independently() {
    let runs = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&runs);
    let step = Step::new("count", move || {
        let counter = Arc::clone(&counter);
        async move { Ok(counter.fetch_add(1, Ordering::Relaxed)) }
    });

    let other = step.clone();
    assert_eq!(step.run().await.unwrap(), 0);
    assert_eq!(other.run().await.unwrap(), 1);
    assert_eq!(runs.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn errors_carry_the_step_name() {
    let step = Step::new("load", || async { Err::<(), _>(Error::message("boom")) });

    let error = step.run().await.unwrap_err();
    assert_eq!(error.step(), Some("load"));
    assert!(!error.is_cancelled());
    assert!(!error.is_timeout());
    assert!(!error.is_retry_exhausted());
    assert_eq!(error.attempts(), None);
    assert_eq!(error.to_string(), "step `load` failed: boom");
}

#[tokio::test]
async fn then_errors_carry_the_continuation_name() {
    let step = Step::value("seed", 1_u32).then("parse", |_| async {
        Err::<u32, _>(Error::message("bad input"))
    });

    let error = step.run().await.unwrap_err();
    assert_eq!(error.step(), Some("parse"));
    assert_eq!(error.to_string(), "step `parse` failed: bad input");
}

#[tokio::test]
async fn a_cancelled_error_from_inside_a_step_is_not_renamed() {
    let step = Step::new("inner", || async { Err::<(), _>(Error::Cancelled) });

    let error = step.run().await.unwrap_err();
    assert!(error.is_cancelled());
    assert_eq!(error.step(), None);
}

#[test]
fn steps_and_their_run_futures_are_send_and_sync() {
    assert_send_sync::<Step<i32>>();
    let step = Step::value("answer", 42);
    assert_send(step.run());
}
