use crate::Error;
use laravel::http::client::{
    PendingRequest,
    reqwest::{Certificate, Identity, Proxy, redirect::Policy},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Serializable transport configuration for Laravel's HTTP client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportOptions {
    /// Verify the destination's TLS certificate. Keep this enabled in production.
    pub verify_ssl: bool,
    /// Optional PEM CA bundle path, readable on workers.
    pub ca_bundle: Option<PathBuf>,
    /// Proxy URL for HTTP and HTTPS.
    pub proxy: Option<String>,
    /// PEM file containing an unencrypted client certificate and private key.
    pub identity: Option<PathBuf>,
    /// Maximum followed redirects. Zero refuses redirects, protecting signed payloads.
    pub max_redirects: usize,
}

impl Default for TransportOptions {
    fn default() -> Self {
        Self {
            verify_ssl: true,
            ca_bundle: None,
            proxy: None,
            identity: None,
            max_redirects: 0,
        }
    }
}

impl TransportOptions {
    pub(crate) fn apply(&self, request: PendingRequest) -> Result<PendingRequest, Error> {
        let read = |path: &PathBuf| {
            std::fs::read(path).map_err(|error| Error::Transport(error.to_string()))
        };
        let ca = self
            .ca_bundle
            .as_ref()
            .map(|path| {
                Certificate::from_pem_bundle(&read(path)?)
                    .map_err(|error| Error::Transport(error.to_string()))
            })
            .transpose()?;
        let identity = self
            .identity
            .as_ref()
            .map(|path| {
                Identity::from_pem(&read(path)?)
                    .map_err(|error| Error::Transport(error.to_string()))
            })
            .transpose()?;
        let proxy = self
            .proxy
            .as_ref()
            .map(|url| Proxy::all(url).map_err(|error| Error::Transport(error.to_string())))
            .transpose()?;
        let verify = self.verify_ssl;
        let redirects = self.max_redirects;
        Ok(request.configure_transport(move |mut builder| {
            builder =
                builder
                    .tls_danger_accept_invalid_certs(!verify)
                    .redirect(if redirects == 0 {
                        Policy::none()
                    } else {
                        Policy::limited(redirects)
                    });
            if let Some(certs) = &ca {
                for cert in certs {
                    builder = builder.add_root_certificate(cert.clone());
                }
            }
            if let Some(identity) = &identity {
                builder = builder.identity(identity.clone());
            }
            if let Some(proxy) = &proxy {
                builder = builder.proxy(proxy.clone());
            }
            builder
        }))
    }
}
