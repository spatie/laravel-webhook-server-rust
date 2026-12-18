---
title: Installation and setup
weight: 2
---

Requires Rust 1.99+, Laravel Rust 0.3 or later, and Package Tools 0.1.10 or later.

```sh
cargo add spatie-laravel-webhook-server
```

The Cargo package is `spatie-laravel-webhook-server`; Rust imports use `spatie_laravel_webhook_server`.

Register the provider and override typed defaults through the application's configuration:

```rust
use laravel::{Application, config::Env};
use spatie_laravel_webhook_server::{Config, service_provider};

let app = Application::configure()
    .replace_env(Env::default())
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.set(Config { tries: 5, queue: "webhooks".into(), ..Config::default() });
    })
    .create();

assert_eq!(app.config().section::<Config>().tries, 5);
```

Real applications can keep normal environment loading instead of `replace_env`. The provider uses the package's `Config` type as its identity so Laravel Rust 0.4 keeps it alongside other nested package providers. Defaults run before application overrides. This package needs no database model, migrations or installation commands.

Run dispatch inside `app.scope(...)`, or an existing Laravel request/job scope. Queued dispatch uses the application's queue connection by default. Choose a persistent queue connection and run Laravel's queue worker for background delivery. A `sync` connection executes immediately and does not replay released attempts.

Register custom backoff strategies and event publishers in every worker as well as the web application. The job stores a strategy name, not an unserializable trait object. Configure worker hard timeouts longer than the webhook HTTP timeout.

See [sending webhooks](sending-webhooks.md), [retrying failed webhooks](retrying-failed-webhooks.md), and the [API reference](https://docs.rs/spatie-laravel-webhook-server).
