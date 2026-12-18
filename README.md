# choreograph

[![CI](https://github.com/BenjaminLucier/choreograph/actions/workflows/ci.yml/badge.svg)](https://github.com/BenjaminLucier/choreograph/actions/workflows/ci.yml)
![MSRV](https://img.shields.io/badge/MSRV-1.85-blue)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

> **Redesign in progress.** choreograph is becoming an informal, headless Slack for agents: an MCP
> server where agents from any provider keep each other up to date. See the
> [specification](docs/spec.md). The workflow library described below (`0.0.1`) will be replaced.

Typed, in-process async workflow orchestration on `tokio`.

`choreograph` is a small library for complicated async work: many tasks
running in parallel, waiting for each other, failing and retrying, timing out,
and stopping cleanly when cancelled. There is no server and no scheduler
process; a workflow is a value inside your program.

> **Status:** early development, `0.0.x`. Every release may break the API.

## What it gives you

- **Typed steps:** a `Step<T>` is a lazy, reusable async computation. The
  output type flows through the workflow, so a step that needs another step's
  result cannot run before it exists.
- **Composition:** `map` and `then` sequence work, `and_then` chooses the next
  step from a value.
- **Fan-out and fan-in:** `join` runs two to four steps concurrently, `join_all`
  runs a collection, and `for_each` runs one step per item with a concurrency
  limit. Outputs come back in input order.
- **Retries and timeouts:** `retry` takes a `Retry` policy with exponential
  backoff, a fixed delay and a cap; `timeout` drops slow work and fails with
  `Error::Timeout`. Nest them in either direction to time out one attempt or
  the whole retry loop.
- **Cancellation:** `run_with` takes a `CancellationToken` (re-exported from
  `tokio-util`). Cancelling drops the workflow and all parallel work inside it.
- **Useful errors:** errors carry the step name, attempts and source, with
  `is_cancelled`, `is_timeout` and `is_retry_exhausted` for matching.

## Example

```rust
use std::time::Duration;

use choreograph::{CancellationToken, Error, Retry, Step, for_each, join};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let fetch_user = Step::new("fetch user", || async { Ok("ada".to_owned()) })
        .retry(Retry::new(3).with_delay(Duration::from_millis(50)))
        .timeout(Duration::from_secs(1));
    let fetch_orders = Step::value("fetch orders", vec![10_u32, 20, 30]);

    let workflow = join((fetch_user, fetch_orders)).and_then(|(user, orders)| {
        for_each(orders, 2, move |order| {
            let label = format!("{user}/order-{order}");
            Step::new("fetch order", move || {
                let label = label.clone();
                async move { Ok::<_, Error>(label) }
            })
        })
    });

    let cancel = CancellationToken::new();
    let orders = workflow.run_with(&cancel).await?;
    assert_eq!(orders.len(), 3);
    Ok(())
}
```

The complete runnable version is in
[`examples/pipeline.rs`](examples/pipeline.rs):
`cargo run --example pipeline`.

## Status and direction

`0.0.1` is the first sketch of the API. Durability and checkpointing are not
implemented yet; everything runs in the caller's process. The plan is to keep
the core small and add optional checkpointing behind a trait, so a workflow
can resume without a server.

## Minimum Rust version

Rust 1.85. Raising it is a minor-version change.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
