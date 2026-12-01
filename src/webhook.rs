use crate::{Config, Error, EventData, EventKind, Signer, TransportOptions, WebhookDispatcher};
use laravel::http::{
    Method,
    header::{HeaderName, HeaderValue},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fmt, sync::Arc, time::Duration};

/// A JSON value or an unchanged binary body.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Payload {
    /// Encoded once before dispatch.
    Json(Value),
    /// Sent exactly as provided.
    Raw(Vec<u8>),
}

/// Serializable delivery data. The signing secret is deliberately absent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedWebhook {
    /// Stable delivery identifier shared by retries.
    pub uuid: String,
    /// Absolute HTTP(S) destination.
    pub url: String,
    /// Uppercase HTTP verb.
    pub http_verb: String,
    /// Original payload for GET queries and listeners.
    pub payload: Payload,
    /// Prepared signed bytes, reused unchanged on every attempt.
    pub body: Vec<u8>,
    /// Headers including signature and delivery ID.
    pub headers: BTreeMap<String, String>,
    /// Local-only application metadata.
    pub meta: Value,
    /// Application tags.
    pub tags: Vec<String>,
    /// Target queue.
    pub queue: String,
    /// Target connection or application default.
    pub connection: Option<String>,
    /// Total attempts allowed.
    pub tries: u32,
    /// Timeout for each HTTP attempt.
    pub timeout: Duration,
    /// Named strategy resolved from worker configuration.
    pub backoff_strategy: String,
    /// HTTP retry allowlist; `None` retries all non-2xx responses.
    pub retryable_status_codes: Option<Vec<u16>>,
    /// Honor the receiver's minimum delay.
    pub respect_retry_after: bool,
    /// Apply full jitter before Retry-After.
    pub retry_with_jitter: bool,
    /// Propagate final delivery failures.
    pub throw_exception_on_failure: bool,
    /// Add a fresh Unix timestamp in this header on each attempt.
    pub timestamp_header_name: Option<String>,
    /// Native HTTP transport options.
    pub transport: TransportOptions,
}

/// Fluent webhook builder. Dispatch must be awaited inside an application scope.
#[must_use]
pub struct WebhookCall {
    config: Config,
    webhook: PreparedWebhook,
    secret: Option<Vec<u8>>,
    sign: bool,
}

impl fmt::Debug for WebhookCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WebhookCall")
            .field("webhook", &self.webhook)
            .field("secret", &"[REDACTED]")
            .field("sign", &self.sign)
            .finish_non_exhaustive()
    }
}

impl WebhookCall {
    /// Create from the current application's package configuration.
    pub fn create() -> Self {
        Self::with_config(laravel::config::config().section::<Config>().clone())
    }

    /// Create with explicit defaults (also useful before entering application scope).
    pub fn with_config(config: Config) -> Self {
        let webhook = PreparedWebhook {
            uuid: uuid::Uuid::new_v4().to_string(),
            url: String::new(),
            http_verb: config.http_verb.clone(),
            payload: Payload::Json(serde_json::json!({})),
            body: Vec::new(),
            headers: config.headers.clone(),
            meta: serde_json::json!({}),
            tags: config.tags.clone(),
            queue: config.queue.clone(),
            connection: config.connection.clone(),
            tries: config.tries,
            timeout: config.timeout,
            backoff_strategy: config.backoff_strategy.clone(),
            retryable_status_codes: config.retryable_status_codes.clone(),
            respect_retry_after: config.respect_retry_after,
            retry_with_jitter: config.retry_with_jitter,
            throw_exception_on_failure: config.throw_exception_on_failure,
            timestamp_header_name: None,
            transport: config.transport.clone(),
        };
        Self {
            config,
            webhook,
            secret: None,
            sign: true,
        }
    }

    /// Set the destination.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.webhook.url = url.into();
        self
    }
    /// Set the JSON payload.
    pub fn payload(mut self, payload: Value) -> Self {
        self.webhook.payload = Payload::Json(payload);
        self
    }
    /// Send unchanged bytes, such as XML or pre-encoded JSON.
    pub fn send_raw_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.webhook.payload = Payload::Raw(body.into());
        self
    }
    /// Set the shared secret, which is consumed before queue serialization.
    pub fn use_secret(mut self, secret: impl Into<Vec<u8>>) -> Self {
        self.secret = Some(secret.into());
        self
    }
    /// Disable signing; no secret is required.
    pub fn do_not_sign(mut self) -> Self {
        self.sign = false;
        self
    }
    /// Replace the signer for this call.
    pub fn sign_using(mut self, signer: Arc<dyn Signer>) -> Self {
        self.config.signer = signer;
        self
    }
    /// Replace the native job dispatcher for this call.
    pub fn use_job(mut self, dispatcher: Arc<dyn WebhookDispatcher>) -> Self {
        self.config.dispatcher = dispatcher;
        self
    }
    /// Set a stable application-defined delivery ID.
    pub fn uuid(mut self, uuid: impl Into<String>) -> Self {
        self.webhook.uuid = uuid.into();
        self
    }
    /// Read the delivery ID before dispatch.
    pub fn get_uuid(&self) -> &str {
        &self.webhook.uuid
    }
    /// Read the destination before dispatch.
    pub fn get_url(&self) -> &str {
        &self.webhook.url
    }
    /// Select a queue.
    pub fn on_queue(mut self, queue: impl Into<String>) -> Self {
        self.webhook.queue = queue.into();
        self
    }
    /// Select a connection; `None` restores the application's default.
    pub fn on_connection(mut self, connection: Option<String>) -> Self {
        self.webhook.connection = connection;
        self
    }
    /// Set a standard or custom HTTP method.
    pub fn use_http_verb(mut self, verb: impl Into<String>) -> Self {
        self.webhook.http_verb = verb.into();
        self
    }
    /// Set total attempts, validated at preparation.
    pub fn maximum_tries(mut self, tries: u32) -> Self {
        self.webhook.tries = tries;
        self
    }
    /// Set timeout per HTTP attempt, validated at preparation.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.webhook.timeout = timeout;
        self
    }
    /// Select a named worker backoff strategy.
    pub fn use_backoff_strategy(mut self, name: impl Into<String>) -> Self {
        self.webhook.backoff_strategy = name.into();
        self
    }
    /// Restrict HTTP-status retries. Connection failures still retry.
    pub fn retry_on(mut self, statuses: Option<Vec<u16>>) -> Self {
        self.webhook.retryable_status_codes = statuses;
        self
    }
    /// Respect Retry-After as a minimum delay.
    pub fn respect_retry_after(mut self, enabled: bool) -> Self {
        self.webhook.respect_retry_after = enabled;
        self
    }
    /// Apply full jitter to backoff.
    pub fn with_jitter(mut self, enabled: bool) -> Self {
        self.webhook.retry_with_jitter = enabled;
        self
    }
    /// Add or replace a header case-insensitively.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        self.webhook
            .headers
            .retain(|key, _| !key.eq_ignore_ascii_case(&name));
        self.webhook.headers.insert(name, value.into());
        self
    }
    /// Rename or disable the delivery ID header.
    pub fn with_webhook_id_header(mut self, name: Option<String>) -> Self {
        self.config.webhook_id_header_name = name;
        self
    }
    /// Add or remove the per-attempt timestamp header.
    pub fn use_timestamp(mut self, enabled: bool) -> Self {
        self.webhook.timestamp_header_name =
            enabled.then(|| self.config.timestamp_header_name.clone());
        self
    }
    /// Attach local metadata, never sent to the receiver.
    pub fn meta(mut self, meta: Value) -> Self {
        self.webhook.meta = meta;
        self
    }
    /// Attach application tags to jobs and events.
    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.webhook.tags = tags;
        self
    }
    /// Replace HTTP transport options.
    pub fn transport(mut self, transport: TransportOptions) -> Self {
        self.webhook.transport = transport;
        self
    }
    /// Propagate final failures instead of deleting the failed delivery.
    pub fn throw_exception_on_failure(mut self, enabled: bool) -> Self {
        self.webhook.throw_exception_on_failure = enabled;
        self
    }

    /// Validate, serialize and sign once without sending anything.
    pub fn prepare(mut self) -> Result<PreparedWebhook, Error> {
        let url = laravel::http::client::reqwest::Url::parse(&self.webhook.url)
            .map_err(|_| Error::InvalidUrl)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::InvalidUrl);
        }
        if self.webhook.tries == 0 || self.webhook.timeout.is_zero() {
            return Err(Error::InvalidPolicy);
        }
        if !self
            .config
            .backoff_strategies
            .contains_key(&self.webhook.backoff_strategy)
        {
            return Err(Error::UnknownBackoff(self.webhook.backoff_strategy.clone()));
        }
        self.webhook.http_verb = self.webhook.http_verb.to_ascii_uppercase();
        Method::from_bytes(self.webhook.http_verb.as_bytes())
            .map_err(|error| Error::InvalidRequest(error.to_string()))?;
        if self.webhook.http_verb == "GET"
            && !matches!(&self.webhook.payload, Payload::Json(value) if value.is_object())
        {
            return Err(Error::InvalidRequest(
                "GET payload must be a JSON object".into(),
            ));
        }
        self.webhook.body = self.config.serializer.serialize(&self.webhook.payload)?;
        if let Some(name) = self.config.webhook_id_header_name.clone()
            && !self
                .webhook
                .headers
                .keys()
                .any(|key| key.eq_ignore_ascii_case(&name))
        {
            self.webhook.headers.insert(name, self.webhook.uuid.clone());
        }
        if self.sign {
            let secret = self
                .secret
                .as_deref()
                .filter(|secret| !secret.is_empty())
                .ok_or(Error::MissingSecret)?;
            let signer = &self.config.signer;
            let signature =
                signer.calculate_signature(&self.webhook.url, &self.webhook.body, secret)?;
            let name = signer.signature_header_name().to_owned();
            self = self.with_header(name, signature);
        }
        for (name, value) in &self.webhook.headers {
            HeaderName::try_from(name.as_str())
                .map_err(|error| Error::InvalidRequest(error.to_string()))?;
            HeaderValue::try_from(value.as_str())
                .map_err(|error| Error::InvalidRequest(error.to_string()))?;
        }
        if let Some(name) = &self.webhook.timestamp_header_name {
            HeaderName::try_from(name.as_str())
                .map_err(|error| Error::InvalidRequest(error.to_string()))?;
        }
        Ok(self.webhook)
    }

    /// Prepare and queue the configured job, emitting a dispatching event first.
    pub async fn dispatch(self) -> laravel::Result<()> {
        let config = self.config.clone();
        let webhook = self.prepare()?;
        config
            .events
            .dispatch(
                EventKind::Dispatching,
                EventData {
                    webhook: webhook.clone(),
                    attempt: 0,
                    response: None,
                    error_type: None,
                    error_message: None,
                    elapsed: Duration::ZERO,
                },
            )
            .await?;
        config.dispatcher.dispatch(webhook, false).await
    }
    /// Prepare and execute one attempt immediately, without waiting or retrying.
    pub async fn dispatch_sync(self) -> laravel::Result<()> {
        let dispatcher = self.config.dispatcher.clone();
        dispatcher.dispatch(self.prepare()?, true).await
    }
    /// Dispatch only when the condition is true; otherwise do not validate or prepare.
    pub async fn dispatch_if(self, condition: bool) -> laravel::Result<()> {
        if condition {
            self.dispatch().await?;
        }
        Ok(())
    }
    /// Dispatch unless the condition is true.
    pub async fn dispatch_unless(self, condition: bool) -> laravel::Result<()> {
        self.dispatch_if(!condition).await
    }
    /// Dispatch synchronously only when the condition is true.
    pub async fn dispatch_sync_if(self, condition: bool) -> laravel::Result<()> {
        if condition {
            self.dispatch_sync().await?;
        }
        Ok(())
    }
    /// Dispatch synchronously unless the condition is true.
    pub async fn dispatch_sync_unless(self, condition: bool) -> laravel::Result<()> {
        self.dispatch_sync_if(!condition).await
    }
}
