// SPDX-License-Identifier: GPL-3.0-or-later

//! TLS for control and data connections.
//!
//! A [`TlsSession`] is the TLS state of one FTP session: it secures the
//! control connection and every data connection that belongs to it, so that
//! data connections can resume the control connection's TLS session, which
//! several servers insist on.
//!
//! The default backend is rustls ([`rustls_backend`]): TLS 1.2 and 1.3 only.
//! Sites that need older protocols get a different backend, chosen per site.

pub mod rustls_backend;

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use crate::stream::BoxStream;

/// The SHA-256 digest of a certificate in DER form.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub [u8; 32]);

impl Fingerprint {
    /// Computes the fingerprint of a DER-encoded certificate.
    #[must_use]
    pub fn of(der: &[u8]) -> Self {
        use sha2::Digest;
        Self(sha2::Sha256::digest(der).into())
    }

    /// Parses the hexadecimal form, with or without `:` separators.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits: Vec<u8> = text
            .bytes()
            .filter(|byte| *byte != b':' && !byte.is_ascii_whitespace())
            .collect();
        if digits.len() != 64 {
            return None;
        }
        let mut bytes = [0u8; 32];
        for (slot, pair) in bytes.iter_mut().zip(digits.chunks(2)) {
            let pair = std::str::from_utf8(pair).ok()?;
            *slot = u8::from_str_radix(pair, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, byte) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(":")?;
            }
            write!(f, "{byte:02X}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({self})")
    }
}

/// A TLS protocol version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TlsVersion {
    /// TLS 1.2.
    Tls12,
    /// TLS 1.3.
    Tls13,
}

/// Which server certificates are accepted.
#[derive(Debug, Clone)]
pub struct TrustPolicy {
    /// Accept certificates that chain to a root trusted by the operating system.
    pub system_roots: bool,
    /// Additional trusted roots, DER-encoded.
    pub extra_roots: Vec<Vec<u8>>,
    /// Certificates accepted by fingerprint, whatever they chain to and
    /// whatever name they carry. This is how self-signed certificates, the
    /// norm on private servers, are trusted after the user approves them once.
    pub pinned: Vec<Fingerprint>,
    /// Require data connections to present the control connection's
    /// certificate. Turn off for servers that hand data connections to other
    /// machines with certificates of their own; the certificate must then
    /// pass the same checks as a control connection's.
    pub data_certificate_must_match: bool,
    /// Lowest protocol version offered.
    pub min_version: TlsVersion,
    /// Highest protocol version offered.
    pub max_version: TlsVersion,
}

impl Default for TrustPolicy {
    fn default() -> Self {
        Self {
            system_roots: true,
            extra_roots: Vec::new(),
            pinned: Vec::new(),
            data_certificate_must_match: true,
            min_version: TlsVersion::Tls12,
            max_version: TlsVersion::Tls13,
        }
    }
}

/// What was negotiated on a secured connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsInfo {
    /// The protocol, for display: `TLS 1.3`.
    pub protocol: String,
    /// The cipher suite's name.
    pub cipher: String,
    /// Whether an earlier session was resumed instead of a full handshake.
    pub resumed: bool,
}

/// A stream after the TLS handshake.
pub struct Secured {
    /// The encrypted stream.
    pub stream: BoxStream,
    /// What was negotiated.
    pub info: TlsInfo,
}

impl fmt::Debug for Secured {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Secured")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

/// Why a connection could not be secured.
#[derive(Debug, thiserror::Error)]
pub enum TlsError {
    /// The server's certificate is not trusted. The certificate is included
    /// so the user can be shown it and asked whether to trust it.
    #[error("the server's certificate is not trusted ({reason}); fingerprint {fingerprint}")]
    UntrustedCertificate {
        /// SHA-256 of the certificate.
        fingerprint: Fingerprint,
        /// The certificate, DER-encoded.
        certificate: Vec<u8>,
        /// Why verification failed.
        reason: String,
    },
    /// The handshake failed for another reason: no common protocol version or
    /// cipher, a malformed message, a dropped connection.
    #[error("TLS handshake failed: {0}")]
    Handshake(String),
    /// The server and the default backend have no protocol version or cipher
    /// in common: the server said so, or chose something this backend does
    /// not have. Only the legacy backend can reach such a server.
    #[error(
        "TLS handshake failed: the server offers only encryption that is no longer considered secure ({0})"
    )]
    Outdated(String),
    /// The trust policy cannot be turned into a working configuration.
    #[error("invalid TLS configuration: {0}")]
    Configuration(String),
}

/// Reads the certificates in a PEM file and returns them DER-encoded.
///
/// Anything in the file that is not a certificate (a private key, comments) is skipped.
pub fn certificates_from_pem(pem: &[u8]) -> Result<Vec<Vec<u8>>, TlsError> {
    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject;

    CertificateDer::pem_slice_iter(pem)
        .map(|certificate| certificate.map(|der| der.as_ref().to_vec()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| TlsError::Configuration(format!("invalid PEM data: {error}")))
}

/// The future returned by [`TlsSession`] methods.
pub type TlsFuture<'a> = Pin<Box<dyn Future<Output = Result<Secured, TlsError>> + Send + 'a>>;

/// The TLS state of one FTP session.
pub trait TlsSession: Send + Sync {
    /// Performs the handshake on the control connection.
    fn secure_control(&self, stream: BoxStream) -> TlsFuture<'_>;

    /// Performs the handshake on a data connection of the same session,
    /// offering to resume the control connection's TLS session.
    fn secure_data(&self, stream: BoxStream) -> TlsFuture<'_>;

    /// The certificate accepted on the control connection, DER-encoded.
    fn control_certificate(&self) -> Option<Vec<u8>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_formatting_round_trips() {
        let fingerprint = Fingerprint::of(b"not really a certificate");
        let text = fingerprint.to_string();
        assert_eq!(text.len(), 32 * 2 + 31);
        assert!(
            text.bytes()
                .all(|byte| byte == b':' || byte.is_ascii_hexdigit())
        );
        assert_eq!(Fingerprint::from_hex(&text), Some(fingerprint));
        assert_eq!(
            Fingerprint::from_hex(&text.replace(':', "").to_lowercase()),
            Some(fingerprint)
        );
    }

    #[test]
    fn known_sha256_value() {
        // SHA-256 of the empty string.
        let expected = "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855";
        assert_eq!(Fingerprint::of(b"").to_string().replace(':', ""), expected);
    }

    #[test]
    fn malformed_fingerprints_are_rejected() {
        for text in [
            "",
            "abcd",
            "zz".repeat(32).as_str(),
            "ab".repeat(31).as_str(),
            "ab".repeat(33).as_str(),
        ] {
            assert_eq!(Fingerprint::from_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn pem_without_certificates_gives_nothing() {
        assert_eq!(
            certificates_from_pem(b"just some text\n").unwrap(),
            Vec::<Vec<u8>>::new()
        );
        assert!(
            certificates_from_pem(b"-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n")
                .is_err()
        );
    }

    #[test]
    fn default_policy_is_strict() {
        let policy = TrustPolicy::default();
        assert!(policy.system_roots && policy.data_certificate_must_match);
        assert!(policy.pinned.is_empty() && policy.extra_roots.is_empty());
        assert_eq!(
            (policy.min_version, policy.max_version),
            (TlsVersion::Tls12, TlsVersion::Tls13)
        );
    }
}
