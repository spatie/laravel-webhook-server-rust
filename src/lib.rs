#![doc = include_str!("../README.md")]

mod backoff;
mod config;
mod error;
mod events;
mod job;
mod signer;
mod transport;
mod webhook;

pub use backoff::{BackoffStrategy, ExponentialBackoffStrategy};
pub use config::{BodySerializer, Config, JsonBodySerializer, service_provider};
pub use error::Error;
pub use events::{
    DispatchingWebhookCallEvent, EventData, EventKind, FinalWebhookCallFailedEvent, LaravelEvents,
    ResponseData, WebhookCallFailedEvent, WebhookCallSucceededEvent, WebhookEvents,
};
pub use job::{CallWebhookJob, LaravelDispatcher, WebhookDispatcher};
pub use signer::{DefaultSigner, Signer};
pub use transport::TransportOptions;
pub use webhook::{Payload, PreparedWebhook, WebhookCall};

/// An asynchronous extension point's sendable future.
pub type WebhookFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
