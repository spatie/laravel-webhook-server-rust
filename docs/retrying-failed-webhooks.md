---
title: Retrying failed webhooks
weight: 5
---

A response outside 2xx, a connection failure or a timeout fails the attempt. Redirects are not followed by default. Three attempts are allowed, with delays of 10 and 100 seconds. With more attempts, exponential backoff grows through 1,000 and 10,000 to a maximum of 100,000 seconds.

Set `Config.tries` and `Config.timeout`, or call `maximum_tries(5)` and `timeout(Duration::from_secs(5))`. Zero attempts and zero timeout are rejected before dispatch.

## Response-aware retries

Use `retry_on(Some(vec![408, 425, 429, 500, 502, 503, 504]))` to restrict HTTP retries. `retry_on(None)` restores retrying all non-2xx statuses; `Some(vec![])` disables status retries but not connection-failure retries.

`respect_retry_after(true)` reads non-negative seconds or an HTTP date as a minimum delay. Invalid values are ignored and past dates add no delay. `with_jitter(true)` randomizes the strategy's delay from zero through its whole-second delay, inclusive. Retry-After applies after jitter and never shortens it.

These options default to false and also have corresponding `Config` fields. Queue drivers impose delay and payload limits. Ensure your configured strategy and the receiver's requested delay fit your driver.

## Custom backoff strategies

```rust
use std::{sync::Arc, time::Duration};
use spatie_laravel_webhook_server::{BackoffStrategy, Config};

#[derive(Debug)]
struct LinearBackoff;

impl BackoffStrategy for LinearBackoff {
    fn wait_after_attempt(&self, attempt: u32) -> Duration {
        Duration::from_secs(u64::from(attempt) * 15)
    }
}

let mut config = Config::default();
config.backoff_strategies.insert("linear".into(), Arc::new(LinearBackoff));
config.backoff_strategy = "linear".into();
assert_eq!(config.backoff_strategies["linear"].wait_after_attempt(2), Duration::from_secs(30));
```

Register the same name on every worker. Select it per call with `use_backoff_strategy("linear")`. Unknown names fail preparation, or fail the worker if its configuration no longer contains the name.

## Queue limits and final failures

Retries release the native Laravel job with a delay. They are not HTTP-client retry loops. Synchronous delivery and the `sync` queue connection make one attempt only and emit final-failure events immediately when it fails.

By default, a final delivery failure emits both failed and final-failed events and deletes the delivery job. Enable `throw_exception_on_failure(true)` to mark the queue job failed and return an error synchronously. Event-listener errors propagate independently of this setting.

The package enforces per-call attempt limits inside its handler; configure worker hard timeouts above the HTTP timeout. A process killed before the handler can finish cannot emit a result event. Queue storage/worker failures remain Laravel's responsibility.
