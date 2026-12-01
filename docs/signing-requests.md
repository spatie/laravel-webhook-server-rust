---
title: Signing requests
weight: 4
---

The default signer calculates HMAC-SHA256 over the exact prepared body, encoded as lowercase hexadecimal in the `Signature` header. Share a secret with the receiver and set it using `use_secret`. Receivers should verify against the raw received body using a constant-time MAC verification function.

Raw bytes are unchanged; JSON is encoded before signing. The URL, headers, delivery ID and timestamp header are not authenticated by the default signer. GET sends query parameters and signs the payload's JSON representation instead.

## Change or disable the signature header

Set `Config.signer` to `Arc::new(DefaultSigner { header_name: "X-Signature".into() })`. Use `do_not_sign()` to omit the package signature without supplying a secret. An explicitly supplied signature header is then left untouched.

## Custom signers

Implement `Signer` and select it with `Config.signer` or per-call `sign_using`:

```rust
use spatie_laravel_webhook_server::{DefaultSigner, Error, Signer};

#[derive(Debug)]
struct UrlAwareSigner;

impl Signer for UrlAwareSigner {
    fn signature_header_name(&self) -> &str { "X-Custom-Signature" }

    fn calculate_signature(&self, url: &str, body: &[u8], secret: &[u8]) -> Result<String, Error> {
        let mut message = url.as_bytes().to_vec();
        message.push(b'\n');
        message.extend_from_slice(body);
        DefaultSigner::default().calculate_signature(url, &message, secret)
    }
}
```

The signer sees already-serialized bytes. Do not serialize them again. The secret is used only before dispatch and is absent from `PreparedWebhook` and delivery events. Payloads, headers and metadata may still contain application secrets; protect access to queues and event storage.

## Customize body serialization

Implement `BodySerializer::serialize(&Payload) -> Result<Vec<u8>, Error>` and assign `Config.serializer`. For a per-call encoding, supply pre-encoded bytes through `send_raw_body`. Serialization runs before signing and dispatch. Retries never re-encode the payload.

Laravel HTTP client hooks apply to these requests. A hook that changes signed bytes must update the signature too.
