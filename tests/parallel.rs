//! Public API tests for fan-out and fan-in.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use choreograph::{Error, Step, for_each, join, join_all};

mod common;
use common::DropGuard;

#[tokio::test(start_paused = true)]
async fn join_runs_steps_concurrently_and_preserves_order() {
    let start = tokio::time::Instant::now();
    let a = Step::new("a", || async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        Ok::<_, Error>(1)
    });
    let b = Step::new("b", || async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        Ok::<_, Error>(2)
    });

    assert_eq!(join((a, b)).run().await.unwrap(), (1, 2));
    assert_eq!(start.elapsed(), Duration::from_millis(100));
}

#[tokio::test]
async fn join_accepts_three_and_four_steps() {
    let one = Step::value("one", 1);
    let two = Step::value("two", 2);
    let three = Step::value("three", 3);
    let four = Step::value("four", 4);

    assert_eq!(
        join((one.clone(), two.clone(), three.clone()))
            .run()
            .await
            .unwrap(),
        (1, 2, 3)
    );
    assert_eq!(
        join((one, two, three, four)).run().await.unwrap(),
        (1, 2, 3, 4)
    );
}

#[tokio::test]
async fn join_drops_a_sibling_when_one_step_fails() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let slow = Step::new("slow", move || {
        let guard = DropGuard::new(Arc::clone(&flag));
        async move {
            let _guard = guard;
            tokio::time::sleep(Duration::from_secs(60)).await;
            Ok::<_, Error>(1)
        }
    });
    let failing = Step::new("failing", || async {
        Err::<i32, _>(Error::message("boom"))
    });

    let error = join((slow, failing)).run().await.unwrap_err();
    assert_eq!(error.step(), Some("failing"));
    assert!(dropped.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
async fn join_all_preserves_order_regardless_of_completion_order() {
    let steps = [300_u64, 100, 200].map(|ms| {
        Step::new("sleep", move || async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            Ok::<_, Error>(ms)
        })
    });

    assert_eq!(join_all(steps).run().await.unwrap(), vec![300, 100, 200]);
}

#[tokio::test]
async fn join_all_of_nothing_is_empty() {
    let empty: Vec<Step<i32>> = Vec::new();
    assert_eq!(join_all(empty).run().await.unwrap(), Vec::<i32>::new());
}

#[tokio::test(start_paused = true)]
async fn for_each_preserves_order_and_limits_concurrency() {
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let active_counter = Arc::clone(&active);
    let peak_counter = Arc::clone(&peak);

    let doubled = for_each([1_u32, 2, 3, 4, 5, 6], 2, move |item| {
        let active = Arc::clone(&active_counter);
        let peak = Arc::clone(&peak_counter);
        Step::new("double", move || {
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            async move {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(10)).await;
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(item * 2)
            }
        })
    });

    assert_eq!(doubled.run().await.unwrap(), vec![2, 4, 6, 8, 10, 12]);
    assert_eq!(peak.load(Ordering::SeqCst), 2);
    assert_eq!(active.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn for_each_with_zero_concurrency_runs_one_at_a_time() {
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let active_counter = Arc::clone(&active);
    let peak_counter = Arc::clone(&peak);

    let steps = for_each([1_u32, 2, 3], 0, move |item| {
        let active = Arc::clone(&active_counter);
        let peak = Arc::clone(&peak_counter);
        Step::new("item", move || {
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            async move {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(10)).await;
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(item)
            }
        })
    });

    assert_eq!(steps.run().await.unwrap(), vec![1, 2, 3]);
    assert_eq!(peak.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn for_each_reports_the_failing_item() {
    let steps = for_each([0_u32, 1, 2], 2, |item| {
        Step::new(format!("item {item}"), move || async move {
            if item == 1 {
                Err(Error::message("bad item"))
            } else {
                Ok(item)
            }
        })
    });

    let error = steps.run().await.unwrap_err();
    assert_eq!(error.step(), Some("item 1"));
    assert!(error.to_string().contains("bad item"));
}
