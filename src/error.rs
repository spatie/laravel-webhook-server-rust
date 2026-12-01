/// Errors detected before dispatch or while delivering a webhook.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A webhook needs an absolute HTTP(S) destination.
    #[error("a valid HTTP(S) webhook URL is required")]
    InvalidUrl,
    /// Signing requires a nonempty shared secret.
    #[error("a signing secret is required")]
    MissingSecret,
    /// The retry count or timeout is invalid.
    #[error("tries and timeout must be greater than zero")]
    InvalidPolicy,
    /// A configured worker extension does not exist.
    #[error("unknown backoff strategy: {0}")]
    UnknownBackoff(String),
    /// A request header or HTTP method is invalid.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// Serialization failed before dispatch.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A certificate or proxy could not be configured.
    #[error("invalid transport configuration: {0}")]
    Transport(String),
    /// The last attempt received an unsuccessful response.
    #[error("webhook returned HTTP {0}")]
    HttpStatus(u16),
    /// The framework HTTP client could not complete the request.
    #[error(transparent)]
    Http(#[from] laravel::http::client::Error),
}
