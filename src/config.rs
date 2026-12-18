use crate::{
    BackoffStrategy, CallWebhookJob, DefaultSigner, Error, ExponentialBackoffStrategy,
    LaravelDispatcher, LaravelEvents, Payload, Signer, TransportOptions, WebhookDispatcher,
    WebhookEvents,
};
use laravel::foundation::ServiceProvider;
use spatie_package_tools::Package;
use std::{collections::BTreeMap, fmt::Debug, sync::Arc, time::Duration};

/// Prepares the bytes that are signed and sent, independently of the queue worker.
pub trait BodySerializer: Debug + Send + Sync {
    /// Encode a JSON or raw payload without altering raw bytes.
    fn serialize(&self, payload: &Payload) -> Result<Vec<u8>, Error>;
}

/// Compact JSON encoding and unchanged raw bytes.
#[derive(Debug, Default)]
pub struct JsonBodySerializer;
impl BodySerializer for JsonBodySerializer {
    fn serialize(&self, payload: &Payload) -> Result<Vec<u8>, Error> {
        match payload {
            Payload::Json(value) => Ok(serde_json::to_vec(value)?),
            Payload::Raw(bytes) => Ok(bytes.clone()),
        }
    }
}

/// Application defaults and replaceable delivery services.
#[derive(Debug, Clone)]
pub struct Config {
    /// Queue name for queued dispatch.
    pub queue: String,
    /// Queue connection; `None` uses the application's default.
    pub connection: Option<String>,
    /// Default HTTP verb.
    pub http_verb: String,
    /// Default headers, merged case-insensitively by per-call headers.
    pub headers: BTreeMap<String, String>,
    /// Total attempts, including the first.
    pub tries: u32,
    /// HTTP timeout per attempt.
    pub timeout: Duration,
    /// Statuses to retry; `None` retries every non-2xx, `Some([])` none.
    pub retryable_status_codes: Option<Vec<u16>>,
    /// Respect Retry-After as a minimum delay.
    pub respect_retry_after: bool,
    /// Apply full jitter to the strategy's delay.
    pub retry_with_jitter: bool,
    /// Fail the queue job (or return an error synchronously) on final failure.
    pub throw_exception_on_failure: bool,
    /// Delivery ID header; `None` disables it.
    pub webhook_id_header_name: Option<String>,
    /// Timestamp header, enabled per call.
    pub timestamp_header_name: String,
    /// Tags retained on jobs and events.
    pub tags: Vec<String>,
    /// HTTP transport settings.
    pub transport: TransportOptions,
    /// Signer selected before dispatch; no secret enters the job.
    pub signer: Arc<dyn Signer>,
    /// Body serializer selected before dispatch.
    pub serializer: Arc<dyn BodySerializer>,
    /// Named strategies available to workers; register custom strategies on every worker.
    pub backoff_strategies: BTreeMap<String, Arc<dyn BackoffStrategy>>,
    /// Default strategy name.
    pub backoff_strategy: String,
    /// Replace to emit application-specific event types.
    pub events: Arc<dyn WebhookEvents>,
    /// Replace to construct and dispatch your own native Laravel job.
    pub dispatcher: Arc<dyn WebhookDispatcher>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            queue: "default".into(),
            connection: None,
            http_verb: "POST".into(),
            headers: BTreeMap::from([("Content-Type".into(), "application/json".into())]),
            tries: 3,
            timeout: Duration::from_secs(3),
            retryable_status_codes: None,
            respect_retry_after: false,
            retry_with_jitter: false,
            throw_exception_on_failure: false,
            webhook_id_header_name: Some("Webhook-Id".into()),
            timestamp_header_name: "Timestamp".into(),
            tags: Vec::new(),
            transport: TransportOptions::default(),
            signer: Arc::new(DefaultSigner::default()),
            serializer: Arc::new(JsonBodySerializer),
            backoff_strategies: BTreeMap::from([(
                "exponential".into(),
                Arc::new(ExponentialBackoffStrategy) as Arc<dyn BackoffStrategy>,
            )]),
            backoff_strategy: "exponential".into(),
            events: Arc::new(LaravelEvents),
            dispatcher: Arc::new(LaravelDispatcher::<CallWebhookJob>::new(
                CallWebhookJob::from,
            )),
        }
    }
}

/// Register package configuration through Laravel's native provider lifecycle.
pub fn service_provider() -> impl ServiceProvider {
    Package::<Config>::new("webhook-server").config_defaults(Config::default())
}
