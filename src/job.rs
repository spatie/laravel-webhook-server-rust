use crate::{
    Config, Error, EventData, EventKind, Payload, PreparedWebhook, ResponseData, WebhookFuture,
    backoff::retry_after,
};
use laravel::{
    http::{Method, client},
    queue::{self, Attempt, Job, Queueable, job},
};
use std::{
    fmt,
    time::{Duration, Instant, SystemTime},
};

/// Swappable dispatch boundary for both queued and synchronous delivery.
pub trait WebhookDispatcher: fmt::Debug + Send + Sync {
    /// Dispatch the prepared webhook using an application-specific native job.
    fn dispatch(
        &self,
        webhook: PreparedWebhook,
        synchronous: bool,
    ) -> WebhookFuture<'_, laravel::Result<()>>;
}

/// Adapts a native Laravel job constructor to the package's dispatch boundary.
pub struct LaravelDispatcher<J> {
    make: fn(PreparedWebhook) -> J,
}

impl<J> fmt::Debug for LaravelDispatcher<J> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LaravelDispatcher")
            .field("job", &std::any::type_name::<J>())
            .finish()
    }
}

impl<J> LaravelDispatcher<J> {
    /// Use this constructor to wrap delivery data in your own `#[job]` type.
    pub fn new(make: fn(PreparedWebhook) -> J) -> Self {
        Self { make }
    }
}

impl<J: Job> WebhookDispatcher for LaravelDispatcher<J> {
    fn dispatch(
        &self,
        webhook: PreparedWebhook,
        synchronous: bool,
    ) -> WebhookFuture<'_, laravel::Result<()>> {
        let job = (self.make)(webhook.clone());
        Box::pin(async move {
            if synchronous {
                queue::dispatch_sync(job).await
            } else {
                let mut pending = queue::dispatch(job).on_queue(webhook.queue);
                if let Some(connection) = webhook.connection {
                    pending = pending.on_connection(connection);
                }
                pending.await.map(|_| ())
            }
        })
    }
}

/// Default native queue job. Applications can wrap or entirely replace this job.
#[derive(Debug, Clone, Queueable)]
pub struct CallWebhookJob {
    /// Immutable signed delivery data, safe to serialize through a JSON queue.
    pub webhook: PreparedWebhook,
}

impl From<PreparedWebhook> for CallWebhookJob {
    fn from(webhook: PreparedWebhook) -> Self {
        Self { webhook }
    }
}

// Per-call limits are enforced by run(). A static job limit would cut off calls configured
// with more attempts; the worker's hard timeout can still stop a hung process.
#[job(name = "spatie.webhook-server.call", tries = 4294967295)]
impl CallWebhookJob {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        self.run(attempt).await
    }
}

impl CallWebhookJob {
    /// Run one attempt using the current worker configuration. Custom jobs may delegate here.
    pub async fn run(self, attempt: &Attempt) -> laravel::Result<()> {
        let application_config = laravel::config::config();
        let config = application_config.section::<Config>();
        let strategy = config
            .backoff_strategies
            .get(&self.webhook.backoff_strategy)
            .ok_or_else(|| Error::UnknownBackoff(self.webhook.backoff_strategy.clone()))?;
        let mut webhook = self.webhook;
        if let Some(name) = &webhook.timestamp_header_name {
            let timestamp = u64::try_from(laravel::now().timestamp().as_second())
                .map_err(|error| Error::InvalidRequest(error.to_string()))?
                .to_string();
            webhook
                .headers
                .retain(|key, _| !key.eq_ignore_ascii_case(name));
            webhook.headers.insert(name.clone(), timestamp);
        }
        let started = Instant::now();
        let result = send(&webhook).await;
        let elapsed = started.elapsed();
        let response = match &result {
            Ok(response) => Some(response),
            Err(Error::Http(error)) => error.response(),
            _ => None,
        };
        let failure = match &result {
            Ok(response) if !response.successful() => {
                Some(Error::HttpStatus(response.status().as_u16()))
            }
            _ => None,
        };
        let error = result.as_ref().err().or(failure.as_ref());
        let data = EventData {
            webhook: webhook.clone(),
            attempt: attempt.number(),
            response: response.map(|response| ResponseData {
                status: response.status().as_u16(),
                url: response.url().to_owned(),
                body: response.bytes().to_vec(),
                headers: response
                    .headers()
                    .keys()
                    .map(|name| {
                        (
                            name.to_string(),
                            response
                                .headers()
                                .get_all(name)
                                .iter()
                                .map(|value| value.as_bytes().to_vec())
                                .collect(),
                        )
                    })
                    .collect(),
            }),
            error_type: error.map(|error| {
                match error {
                    Error::HttpStatus(_) => "http_status",
                    _ => "transport",
                }
                .into()
            }),
            error_message: error.map(ToString::to_string),
            elapsed,
        };
        if error.is_none() {
            return config.events.dispatch(EventKind::Succeeded, data).await;
        }

        let retryable = response.is_none_or(|response| {
            webhook
                .retryable_status_codes
                .as_ref()
                .is_none_or(|statuses| statuses.contains(&response.status().as_u16()))
        });
        let final_attempt =
            attempt.connection() == "sync" || attempt.number() >= webhook.tries || !retryable;
        config
            .events
            .dispatch(EventKind::Failed, data.clone())
            .await?;
        if final_attempt {
            config.events.dispatch(EventKind::FinalFailed, data).await?;
            if webhook.throw_exception_on_failure {
                let error = match result {
                    Err(error) => error,
                    Ok(response) => Error::HttpStatus(response.status().as_u16()),
                };
                attempt.fail(error);
            } else {
                attempt.delete();
            }
        } else {
            let mut delay = strategy.wait_after_attempt(attempt.number());
            if webhook.retry_with_jitter {
                delay = Duration::from_secs(rand::random_range(0..=delay.as_secs()));
            }
            if webhook.respect_retry_after {
                let now = SystemTime::try_from(laravel::now().timestamp())
                    .map_err(|error| Error::InvalidRequest(error.to_string()))?;
                if let Some(minimum) = response
                    .and_then(|response| response.header("retry-after"))
                    .and_then(|value| retry_after(value, now))
                {
                    delay = delay.max(minimum);
                }
            }
            // Laravel converts durations to its clock representation; reject overflow rather
            // than wrapping an untrusted Retry-After into an immediate retry.
            if delay.as_secs() > i64::MAX as u64 {
                return Err(Error::InvalidRequest("retry delay is too large".into()).into());
            }
            attempt.release(delay);
        }
        Ok(())
    }
}

async fn send(webhook: &PreparedWebhook) -> Result<client::Response, Error> {
    let method = Method::from_bytes(webhook.http_verb.as_bytes())
        .map_err(|error| Error::InvalidRequest(error.to_string()))?;
    let mut request = client::request(method, &webhook.url).timeout(webhook.timeout);
    if webhook.http_verb == "GET" {
        if let Payload::Json(payload) = &webhook.payload {
            request = request.query(payload);
        }
    } else {
        let content_type = webhook
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map_or("application/json", |(_, value)| value.as_str());
        request = request.body(webhook.body.clone(), content_type);
    }
    request = request.headers(&webhook.headers);
    Ok(webhook.transport.apply(request)?.await?)
}
