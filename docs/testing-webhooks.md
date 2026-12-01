---
title: Testing webhooks
weight: 8
---

## Assert HTTP requests

Use Laravel's HTTP fake in the same application scope as delivery:

```rust
use laravel::{Application, config::Env, http::client};
use serde_json::json;
use spatie_laravel_webhook_server::{WebhookCall, service_provider};

# #[tokio::main]
# async fn main() -> laravel::Result<()> {
let app = Application::configure()
    .replace_env(Env::default())
    .with_providers(|providers| { providers.add(service_provider()); })
    .create();

app.scope(async || {
    let http = client::fake()
        .prevent_stray_requests()
        .with("other-app.com/webhooks", client::response().status(204));

    WebhookCall::create()
        .url("https://other-app.com/webhooks")
        .payload(json!({"order_id": 123}))
        .use_secret("your-shared-secret")
        .dispatch_sync().await?;

    http.assert_sent_count(1).assert_sent(|request| {
        request.method() == "POST" && request.body() == br#"{"order_id":123}"#
            && request.header("signature").is_some()
    });
    Ok::<(), laravel::Error>(())
}).await?;
# Ok(())
# }
```

Fakes are application-local and are not shared with a separate worker process. Use `laravel::testing::RunsJobs` to execute serialized native job attempts and assert delayed release/failure behavior without sleeping through backoff.

## Assert dispatch without executing the job

Inside application scope, use `laravel::queue::fake()` before calling `dispatch().await`, then `assert_pushed::<CallWebhookJob>()`. This records queue dispatch without making an HTTP request. Custom job dispatchers can be asserted using their native job types instead.

## Contributing to the package

See [testing](testing.md) for formatting, Clippy, tests, doctests, packaging and MSRV checks. Integration tests exercise native application configuration, HTTP fakes, queue serialization and an actual local HTTP server. No third-party endpoint or credentials are required for the tests.
