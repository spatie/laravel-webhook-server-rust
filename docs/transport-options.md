---
title: Transport options
weight: 6
---

All outgoing calls use `laravel::http::client`, including Laravel's application client hooks and HTTP fakes. There is no separate HTTP client dependency. Transport settings use the framework's `configure_transport` API and its re-exported transport types.

## Proxies, custom CAs and mutual TLS

```rust
use spatie_laravel_webhook_server::TransportOptions;

let transport = TransportOptions {
    proxy: Some("http://proxy.internal:3128".into()),
    ca_bundle: Some("certificates/ca.pem".into()),
    identity: Some("certificates/client-identity.pem".into()),
    ..TransportOptions::default()
};
assert!(transport.verify_ssl);
```

Assign this to `Config.transport` or pass it to `WebhookCall::transport`. Files must be readable on the worker, not just the web process. The identity PEM contains the client certificate chain and its unencrypted private key. Protect the file's permissions. The framework's rustls transport accepts combined PEM identities; encrypted certificate/key passphrases are not supported. Decrypt into a protected worker-local identity file before use.

The proxy URL applies to all schemes. For scheme-specific proxies or bypass rules, configure Laravel's application HTTP client using its re-exported `reqwest::Proxy` type. The package's explicit settings apply after the application's transport settings.

## TLS verification and redirects

TLS certificates are verified by default. Use a custom CA bundle for private certificate authorities. Disabling `verify_ssl` permits invalid certificates and is not suitable for production.

Redirects are disabled by default so a receiver cannot forward a signed body to a different origin. To explicitly opt in, set `max_redirects` to a nonzero limit. Laravel's native transport then applies its redirect policy. Only send webhooks to trusted destinations; the package does not implement a private-network URL allowlist or DNS-rebinding protection.

The HTTP timeout defaults to three seconds per attempt. This package reports elapsed request time in events. The framework does not expose Guzzle-style transfer statistics, cookie jars or PHP transport objects.
