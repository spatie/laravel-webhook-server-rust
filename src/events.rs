use crate::{PreparedWebhook, WebhookFuture};
use laravel::{event::Event, queue::Queueable};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Debug, time::Duration};

/// Serializable response snapshot, including binary response bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseData {
    /// HTTP response status.
    pub status: u16,
    /// All header values, preserving non-UTF-8 bytes and repeated fields.
    pub headers: BTreeMap<String, Vec<Vec<u8>>>,
    /// Unmodified response bytes.
    pub body: Vec<u8>,
    /// Final response URL.
    pub url: String,
}

/// Request and result context available to synchronous and queued listeners.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventData {
    /// Prepared request, metadata, tags and stable delivery ID (never the secret).
    pub webhook: PreparedWebhook,
    /// One-based attempt number; zero for dispatching.
    pub attempt: u32,
    /// Response if the receiver replied.
    pub response: Option<ResponseData>,
    /// Failure category, such as `http_status` or `transport`.
    pub error_type: Option<String>,
    /// Failure details.
    pub error_message: Option<String>,
    /// Time spent in the framework HTTP client, including reading the response body.
    pub elapsed: Duration,
}

/// Which stage of delivery an event describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// Before queued dispatch (not synchronous dispatch).
    Dispatching,
    /// A successful 2xx response.
    Succeeded,
    /// Any unsuccessful attempt.
    Failed,
    /// No further attempts will be made.
    FinalFailed,
}

/// Replaceable event publisher; implementations can dispatch their own Laravel event types.
pub trait WebhookEvents: Debug + Send + Sync {
    /// Publish one stage, awaiting listeners and propagating their failures.
    fn dispatch(&self, kind: EventKind, data: EventData) -> WebhookFuture<'_, laravel::Result<()>>;
}

/// Publishes the package's four native Laravel events.
#[derive(Debug, Default)]
pub struct LaravelEvents;

/// Emitted before a webhook enters the queue.
#[derive(Debug, Clone, Event, Queueable)]
pub struct DispatchingWebhookCallEvent(pub EventData);
/// Emitted when the receiver returns 2xx.
#[derive(Debug, Clone, Event, Queueable)]
pub struct WebhookCallSucceededEvent(pub EventData);
/// Emitted for every failed delivery attempt.
#[derive(Debug, Clone, Event, Queueable)]
pub struct WebhookCallFailedEvent(pub EventData);
/// Emitted when no more delivery attempts will be made.
#[derive(Debug, Clone, Event, Queueable)]
pub struct FinalWebhookCallFailedEvent(pub EventData);

impl WebhookEvents for LaravelEvents {
    fn dispatch(&self, kind: EventKind, data: EventData) -> WebhookFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            match kind {
                EventKind::Dispatching => DispatchingWebhookCallEvent(data).dispatch().await,
                EventKind::Succeeded => WebhookCallSucceededEvent(data).dispatch().await,
                EventKind::Failed => WebhookCallFailedEvent(data).dispatch().await,
                EventKind::FinalFailed => FinalWebhookCallFailedEvent(data).dispatch().await,
            }
        })
    }
}
