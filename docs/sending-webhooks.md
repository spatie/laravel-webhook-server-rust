---
title: Sending webhooks
weight: 3
---

## Send a JSON payload

```rust,no_run
# async fn example() -> laravel::Result<()> {
use serde_json::json;
use spatie_laravel_webhook_server::WebhookCall;

WebhookCall::create()
    .url("https://other-app.com/webhooks")
    .payload(json!({"order_id": 123}))
    .use_secret("your-shared-secret")
    .dispatch().await?;
# Ok(())
# }
```

The package validates the URL, headers, retry settings and signing secret before dispatch. It prepares JSON once and keeps the same bytes and signature on every retry. `prepare()` returns the serializable `PreparedWebhook` without dispatching it. Secrets do not enter that value or the queue payload.

## Send synchronously or conditionally

Use `dispatch_sync().await` for one immediate attempt. Synchronous delivery never waits or retries. The methods `dispatch_if(bool)`, `dispatch_unless(bool)`, `dispatch_sync_if(bool)` and `dispatch_sync_unless(bool)` skip preparation and dispatch when their condition excludes the call.

## Change the HTTP verb and headers

Use `use_http_verb("PUT")` and `with_header("X-Source", "billing")`. Headers override earlier values case-insensitively. Global defaults live in `Config.http_verb` and `Config.headers`. Standard and custom methods are accepted.

GET sends a JSON object's fields as query parameters while signing its serialized JSON representation, not the empty wire body. Use scalar query values supported by Laravel's query serializer; nested JSON query objects are not supported. A receiver must reproduce that JSON representation to verify GET signatures. Prefer POST for signed payloads.

## Send a raw body

```rust
use spatie_laravel_webhook_server::{Config, WebhookCall};

let webhook = WebhookCall::with_config(Config::default())
    .url("https://other-app.com/webhooks")
    .send_raw_body(b"<root>content</root>".to_vec())
    .with_header("Content-Type", "application/xml")
    .use_secret("your-shared-secret")
    .prepare()?;

assert_eq!(webhook.body, b"<root>content</root>");
# Ok::<(), spatie_laravel_webhook_server::Error>(())
```

`send_raw_body` accepts arbitrary bytes, including non-UTF-8 data. It does not JSON-encode the body. Listeners receive `Payload::Raw` or `Payload::Json` as appropriate.

## Delivery IDs and timestamps

Every call starts with a UUID. Read it with `get_uuid()` or set your own using `uuid("order-123")`. The `Webhook-Id` header remains unchanged across retries. An explicit header of that name takes precedence regardless of casing. Rename or disable it using `with_webhook_id_header(Some("X-Delivery-Id".into()))` or `with_webhook_id_header(None)`.

`use_timestamp(true)` adds a Unix timestamp freshly on each attempt. `Config.timestamp_header_name` renames that header. The default signer authenticates the body only, not the timestamp or ID. For replay protection, place a timestamp in the signed payload, validate its age on the receiver, and make processing idempotent.

## Metadata and tags

Use `meta(json!({"order_id": 123}))` for local context and `with_tags(vec!["billing".into()])` for tags. Both remain on the queued job and events; neither is added to the outgoing HTTP body or headers. This package does not install Horizon or a metrics backend.
