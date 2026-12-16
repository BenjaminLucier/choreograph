//! A small workflow: fan out, retry, join, and cancel safely.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use choreograph::{CancellationToken, Error, Retry, Step, for_each, join};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&attempts);
    let fetch_user = Step::new("fetch user", move || {
        let counter = Arc::clone(&counter);
        async move {
            if counter.fetch_add(1, Ordering::Relaxed) == 0 {
                Err(Error::message("temporary failure"))
            } else {
                Ok::<_, Error>("ada".to_owned())
            }
        }
    })
    .retry(Retry::new(3).with_delay(Duration::from_millis(50)))
    .timeout(Duration::from_secs(1));

    let fetch_orders = Step::value("fetch orders", vec![10_u32, 20, 30]);

    let workflow = join((fetch_user, fetch_orders)).and_then(|(user, orders)| {
        for_each(orders, 2, move |order| {
            let label = format!("{user}/order-{order}");
            Step::new("fetch order", move || {
                let label = label.clone();
                async move {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    Ok::<_, Error>(label)
                }
            })
        })
    });

    let cancel = CancellationToken::new();
    let orders = workflow.run_with(&cancel).await?;
    println!("loaded {} orders: {}", orders.len(), orders.join(", "));
    Ok(())
}
