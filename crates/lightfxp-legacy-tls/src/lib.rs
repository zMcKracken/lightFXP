// SPDX-License-Identifier: GPL-3.0-or-later

//! TLS for sites too old for the default backend.
//!
//! The default backend speaks TLS 1.2 and 1.3 with modern cipher suites and
//! nothing else, on purpose. Some sites still offer only TLS 1.0 or 1.1, or
//! TLS 1.2 with suites that are no longer considered safe. For a site its
//! owner marks as such, and only for that site, this backend is used
//! instead: OpenSSL with its security level lowered.
//!
//! What stays the same: the server's certificate is checked against the
//! same trust policy (roots, or a pinned fingerprint), data connections
//! resume the control connection's session, and a data connection must
//! present the control connection's certificate unless the site says not.

use std::pin::Pin;
use std::sync::Mutex;

use lightfxp_net::{
    BoxStream, Fingerprint, Secured, TlsError, TlsFuture, TlsInfo, TlsSession, TrustPolicy,
};
use openssl::ssl::{
    Ssl, SslContext, SslContextBuilder, SslMethod, SslOptions, SslSession, SslVerifyMode,
    SslVersion,
};
use openssl::x509::{X509, X509VerifyResult};
use tokio_openssl::SslStream;

/// The oldest protocol version a legacy site may be spoken to with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OldestVersion {
    /// TLS 1.0.
    Tls10,
    /// TLS 1.1.
    Tls11,
    /// TLS 1.2, for sites that have it but only with old cipher suites.
    Tls12,
}

/// How a legacy site is spoken to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyOptions {
    /// The oldest protocol version offered.
    pub oldest: OldestVersion,
    /// FlashFXP "Ciphers": an OpenSSL cipher string. Empty for everything
    /// OpenSSL still has.
    pub ciphers: String,
}

impl Default for LegacyOptions {
    fn default() -> Self {
        Self {
            oldest: OldestVersion::Tls10,
            ciphers: String::new(),
        }
    }
}

/// The TLS state of one FTP session with a legacy site.
pub struct OpenSslSession {
    context: SslContext,
    host: String,
    policy: TrustPolicy,
    /// The control connection's session, offered again on data connections.
    /// Kept in its serialised form: every data connection gets a copy of its
    /// own, because OpenSSL marks a session as unusable when a connection
    /// that used it ends without the closing alert, as downloads do when
    /// the server closes first. Sharing one object would let the second
    /// download spoil the session for the third.
    session: Mutex<Option<Vec<u8>>>,
    /// The certificate accepted on the control connection, DER-encoded.
    certificate: Mutex<Option<Vec<u8>>>,
}

fn configuration(error: impl std::fmt::Display) -> TlsError {
    TlsError::Configuration(error.to_string())
}

fn handshake(error: impl std::fmt::Display) -> TlsError {
    TlsError::Handshake(error.to_string())
}

impl OpenSslSession {
    /// Prepares TLS for a session with `host`.
    pub fn new(
        host: &str,
        policy: &TrustPolicy,
        options: &LegacyOptions,
    ) -> Result<Self, TlsError> {
        let mut builder = SslContextBuilder::new(SslMethod::tls_client()).map_err(configuration)?;
        builder
            .set_min_proto_version(Some(match options.oldest {
                OldestVersion::Tls10 => SslVersion::TLS1,
                OldestVersion::Tls11 => SslVersion::TLS1_1,
                OldestVersion::Tls12 => SslVersion::TLS1_2,
            }))
            .map_err(configuration)?;
        // Security level 0 is what lets OpenSSL 3 use the old versions, the
        // old suites and SHA-1 signed certificates at all.
        let ciphers = if options.ciphers.trim().is_empty() {
            "ALL:!aNULL:!eNULL:@SECLEVEL=0".to_owned()
        } else {
            format!("{}:@SECLEVEL=0", options.ciphers.trim())
        };
        builder.set_cipher_list(&ciphers).map_err(configuration)?;
        // A server that drops the connection without the closing TLS alert
        // has ended the file, not broken the session: old servers do.
        builder.set_options(SslOptions::IGNORE_UNEXPECTED_EOF);

        if policy.system_roots {
            builder.set_default_verify_paths().map_err(configuration)?;
        }
        for root in &policy.extra_roots {
            let certificate = X509::from_der(root).map_err(configuration)?;
            builder
                .cert_store_mut()
                .add_cert(certificate)
                .map_err(configuration)?;
        }
        // The handshake is allowed to finish whatever the certificate, and
        // the verdict is read afterwards: a refused certificate has to be
        // shown to the person with its fingerprint, which a handshake that
        // simply fails cannot do.
        builder.set_verify_callback(SslVerifyMode::PEER, |_, _| true);

        Ok(Self {
            context: builder.build(),
            host: host.to_owned(),
            policy: policy.clone(),
            session: Mutex::new(None),
            certificate: Mutex::new(None),
        })
    }

    fn remembered<T: Clone>(slot: &Mutex<Option<T>>) -> Option<T> {
        slot.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    async fn secure(&self, stream: BoxStream, data: bool) -> Result<Secured, TlsError> {
        let mut ssl = Ssl::new(&self.context).map_err(configuration)?;
        // The name the certificate has to carry: checked by OpenSSL as part
        // of the verification read below.
        if let Ok(address) = self.host.parse::<std::net::IpAddr>() {
            ssl.param_mut().set_ip(address).map_err(configuration)?;
        } else {
            ssl.param_mut()
                .set_host(&self.host)
                .map_err(configuration)?;
            ssl.set_hostname(&self.host).map_err(configuration)?;
        }
        if data
            && let Some(serialised) = Self::remembered(&self.session)
            && let Ok(session) = SslSession::from_der(&serialised)
        {
            // SAFETY: `set_session` requires the session to come from the
            // same `SslContext` as the `Ssl` it is given to. Both come from
            // `self.context`: this `Ssl` was made from it a few statements
            // up, and `self.session` is only ever filled, below, from the
            // session of a connection made the same way.
            #[allow(unsafe_code, reason = "see the SAFETY comment")]
            unsafe {
                ssl.set_session(&session).map_err(configuration)?;
            }
        }

        let mut stream = SslStream::new(ssl, stream).map_err(configuration)?;
        Pin::new(&mut stream).connect().await.map_err(handshake)?;

        let ssl = stream.ssl();
        let certificate = ssl
            .peer_certificate()
            .ok_or_else(|| handshake("the server presented no certificate"))?
            .to_der()
            .map_err(handshake)?;
        let fingerprint = Fingerprint::of(&certificate);
        let verdict = ssl.verify_result();
        let trusted = verdict == X509VerifyResult::OK || self.policy.pinned.contains(&fingerprint);
        if !trusted {
            return Err(TlsError::UntrustedCertificate {
                fingerprint,
                certificate,
                reason: verdict.error_string().to_owned(),
            });
        }
        if data {
            let control = Self::remembered(&self.certificate);
            if self.policy.data_certificate_must_match && control.as_ref() != Some(&certificate) {
                return Err(handshake(
                    "the data connection presented another certificate than the control connection",
                ));
            }
        } else {
            *self
                .certificate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(certificate);
            *self
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                ssl.session().and_then(|session| session.to_der().ok());
        }

        let info = TlsInfo {
            protocol: match ssl.version_str() {
                "TLSv1" => "TLS 1.0".to_owned(),
                "TLSv1.1" => "TLS 1.1".to_owned(),
                "TLSv1.2" => "TLS 1.2".to_owned(),
                "TLSv1.3" => "TLS 1.3".to_owned(),
                other => other.to_owned(),
            },
            cipher: ssl
                .current_cipher()
                .map_or_else(String::new, |cipher| cipher.name().to_owned()),
            resumed: ssl.session_reused(),
        };
        Ok(Secured {
            stream: Box::new(stream),
            info,
        })
    }
}

impl TlsSession for OpenSslSession {
    fn secure_control(&self, stream: BoxStream) -> TlsFuture<'_> {
        Box::pin(self.secure(stream, false))
    }

    fn secure_data(&self, stream: BoxStream) -> TlsFuture<'_> {
        Box::pin(self.secure(stream, true))
    }

    fn control_certificate(&self) -> Option<Vec<u8>> {
        Self::remembered(&self.certificate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_can_be_prepared_for_every_oldest_version() {
        for oldest in [
            OldestVersion::Tls10,
            OldestVersion::Tls11,
            OldestVersion::Tls12,
        ] {
            let options = LegacyOptions {
                oldest,
                ciphers: String::new(),
            };
            let session =
                OpenSslSession::new("legacy.example.org", &TrustPolicy::default(), &options);
            assert!(session.is_ok(), "{oldest:?}");
            assert_eq!(
                session
                    .ok()
                    .and_then(|session| session.control_certificate()),
                None
            );
        }
    }

    #[test]
    fn a_cipher_string_openssl_does_not_understand_is_refused() {
        let options = LegacyOptions {
            oldest: OldestVersion::Tls10,
            ciphers: "NOT-A-CIPHER".to_owned(),
        };
        let refused = OpenSslSession::new("h", &TrustPolicy::default(), &options);
        assert!(matches!(refused, Err(TlsError::Configuration(_))));

        let fine = LegacyOptions {
            oldest: OldestVersion::Tls10,
            ciphers: " AES256-SHA:DES-CBC3-SHA ".to_owned(),
        };
        assert!(OpenSslSession::new("h", &TrustPolicy::default(), &fine).is_ok());
    }

    #[test]
    fn roots_that_are_not_certificates_are_refused() {
        let policy = TrustPolicy {
            extra_roots: vec![b"not a certificate".to_vec()],
            ..TrustPolicy::default()
        };
        let refused = OpenSslSession::new("h", &policy, &LegacyOptions::default());
        assert!(matches!(refused, Err(TlsError::Configuration(_))));
    }

    #[test]
    fn the_oldest_default_is_the_oldest_there_is() {
        assert_eq!(LegacyOptions::default().oldest, OldestVersion::Tls10);
        assert!(
            OldestVersion::Tls10 < OldestVersion::Tls11
                && OldestVersion::Tls11 < OldestVersion::Tls12
        );
    }
}
