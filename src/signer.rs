use crate::Error;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::fmt::Debug;

/// Signs the prepared bytes once, before they enter the queue.
pub trait Signer: Debug + Send + Sync {
    /// Header receiving the calculated signature.
    fn signature_header_name(&self) -> &str;
    /// Sign these exact bytes; custom signers may also authenticate the URL.
    fn calculate_signature(&self, url: &str, body: &[u8], secret: &[u8]) -> Result<String, Error>;
}

/// Body-only HMAC-SHA256, encoded as lowercase hexadecimal.
#[derive(Debug, Clone)]
pub struct DefaultSigner {
    /// Signature header name, defaulting to `Signature`.
    pub header_name: String,
}

impl Default for DefaultSigner {
    fn default() -> Self {
        Self {
            header_name: "Signature".into(),
        }
    }
}

impl Signer for DefaultSigner {
    fn signature_header_name(&self) -> &str {
        &self.header_name
    }
    fn calculate_signature(&self, _url: &str, body: &[u8], secret: &[u8]) -> Result<String, Error> {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret)
            .map_err(|error| Error::InvalidRequest(error.to_string()))?;
        mac.update(body);
        Ok(mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect())
    }
}
