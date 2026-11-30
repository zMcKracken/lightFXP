// SPDX-License-Identifier: GPL-3.0-or-later

//! The default TLS backend: rustls, TLS 1.2 and 1.3 only.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{ClientSessionMemoryCache, Resumption, WebPkiServerVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, DigitallySignedStruct, HandshakeKind, ProtocolVersion, RootCertStore,
    SignatureScheme, SupportedProtocolVersion,
};
use tokio_rustls::TlsConnector;

use super::{
    Fingerprint, Secured, TlsError, TlsFuture, TlsInfo, TlsSession, TlsVersion, TrustPolicy,
};
use crate::stream::{BoxStream, LenientEof};

/// How many TLS sessions and tickets are remembered. One control connection
/// and its data connections need very few.
const SESSION_CACHE_SIZE: usize = 16;

/// Whether a failed handshake means the server has nothing this backend
/// accepts: it answered with the alert for that, or picked a version or a
/// cipher suite that was not offered.
fn is_outdated(error: &std::io::Error) -> bool {
    use rustls::AlertDescription as Alert;
    matches!(
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>()),
        Some(
            rustls::Error::AlertReceived(
                Alert::HandshakeFailure | Alert::ProtocolVersion | Alert::InsufficientSecurity
            ) | rustls::Error::PeerIncompatible(_)
        )
    )
}

/// The rustls-backed TLS state of one FTP session.
pub struct RustlsSession {
    /// One connector for the control and the data connections. rustls resumes
    /// a session only under the very verifier that established it, so a
    /// separate configuration for data connections could never resume the
    /// control connection's session, which is the whole point.
    connector: TlsConnector,
    server_name: ServerName<'static>,
    shared: Arc<Shared>,
    /// Handshakes of one session run one at a time, because the verifier
    /// learns from `Shared::role` which kind of connection it is checking.
    gate: tokio::sync::Mutex<()>,
}

/// What the control and data verifiers tell each other and the session.
struct Shared {
    /// The kind of connection whose handshake is in progress.
    role: Mutex<Role>,
    /// The certificate accepted on the control connection.
    control_certificate: Mutex<Option<Vec<u8>>>,
    /// The last certificate that was refused, with the reason.
    rejected: Mutex<Option<(Vec<u8>, String)>>,
}

impl RustlsSession {
    /// Builds the TLS state for a session with the server called `host`.
    ///
    /// `host` is the name or address the user asked to connect to: it is what
    /// certificates are checked against, and what is sent as SNI when it is a
    /// DNS name.
    pub fn new(host: &str, policy: &TrustPolicy) -> Result<Self, TlsError> {
        let provider = crypto_provider();
        let server_name = ServerName::try_from(host.to_owned()).map_err(|_| {
            TlsError::Configuration(format!("`{host}` is neither a host name nor an address"))
        })?;
        let chain = chain_verifier(policy, &provider)?;
        let shared = Arc::new(Shared {
            role: Mutex::new(Role::Control),
            control_certificate: Mutex::new(None),
            rejected: Mutex::new(None),
        });
        let verifier = Verifier {
            chain,
            pinned: policy.pinned.clone(),
            data_certificate_must_match: policy.data_certificate_must_match,
            provider: provider.clone(),
            shared: shared.clone(),
        };
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&versions(policy)?)
            .map_err(|error| TlsError::Configuration(error.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        config.resumption =
            Resumption::store(Arc::new(ClientSessionMemoryCache::new(SESSION_CACHE_SIZE)));

        Ok(Self {
            connector: TlsConnector::from(Arc::new(config)),
            server_name,
            shared,
            gate: tokio::sync::Mutex::new(()),
        })
    }

    async fn handshake(&self, role: Role, stream: BoxStream) -> Result<Secured, TlsError> {
        let _one_at_a_time = self.gate.lock().await;
        *lock(&self.shared.role) = role;
        // A stale refusal must not be blamed on this handshake.
        *lock(&self.shared.rejected) = None;
        let stream = self
            .connector
            .connect(self.server_name.clone(), stream)
            .await
            .map_err(|error| match lock(&self.shared.rejected).take() {
                Some((certificate, reason)) => TlsError::UntrustedCertificate {
                    fingerprint: Fingerprint::of(&certificate),
                    certificate,
                    reason,
                },
                None if is_outdated(&error) => TlsError::Outdated(error.to_string()),
                None => TlsError::Handshake(error.to_string()),
            })?;

        let (_, connection) = stream.get_ref();
        let info = TlsInfo {
            protocol: match connection.protocol_version() {
                Some(ProtocolVersion::TLSv1_3) => "TLS 1.3".to_owned(),
                Some(ProtocolVersion::TLSv1_2) => "TLS 1.2".to_owned(),
                other => format!("{other:?}"),
            },
            cipher: connection
                .negotiated_cipher_suite()
                .map_or_else(String::new, |suite| format!("{:?}", suite.suite())),
            resumed: connection.handshake_kind() == Some(HandshakeKind::Resumed),
        };
        // Only data connections tolerate a peer that closes without `close_notify`.
        let stream: BoxStream = match role {
            Role::Control => Box::new(stream),
            Role::Data => Box::new(LenientEof(stream)),
        };
        Ok(Secured { stream, info })
    }
}

impl TlsSession for RustlsSession {
    fn secure_control(&self, stream: BoxStream) -> TlsFuture<'_> {
        Box::pin(self.handshake(Role::Control, stream))
    }

    fn secure_data(&self, stream: BoxStream) -> TlsFuture<'_> {
        Box::pin(self.handshake(Role::Data, stream))
    }

    fn control_certificate(&self) -> Option<Vec<u8>> {
        lock(&self.shared.control_certificate).clone()
    }
}

impl fmt::Debug for RustlsSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RustlsSession")
            .field("server_name", &self.server_name)
            .finish_non_exhaustive()
    }
}

fn versions(policy: &TrustPolicy) -> Result<Vec<&'static SupportedProtocolVersion>, TlsError> {
    let offered: Vec<&'static SupportedProtocolVersion> = [
        (TlsVersion::Tls13, &rustls::version::TLS13),
        (TlsVersion::Tls12, &rustls::version::TLS12),
    ]
    .into_iter()
    .filter(|(version, _)| (policy.min_version..=policy.max_version).contains(version))
    .map(|(_, supported)| supported)
    .collect();
    if offered.is_empty() {
        return Err(TlsError::Configuration(
            "the minimum TLS version is above the maximum".to_owned(),
        ));
    }
    Ok(offered)
}

/// The verifier for certificate chains, or `None` when only pinned
/// certificates are to be accepted.
fn chain_verifier(
    policy: &TrustPolicy,
    provider: &Arc<CryptoProvider>,
) -> Result<Option<Arc<dyn ServerCertVerifier>>, TlsError> {
    let extra = || {
        policy
            .extra_roots
            .iter()
            .map(|der| CertificateDer::from(der.clone()))
    };
    if policy.system_roots {
        let verifier =
            rustls_platform_verifier::Verifier::new_with_extra_roots(extra(), provider.clone())
                .map_err(|error| TlsError::Configuration(error.to_string()))?;
        return Ok(Some(Arc::new(verifier)));
    }
    if policy.extra_roots.is_empty() {
        return Ok(None);
    }
    let mut roots = RootCertStore::empty();
    for certificate in extra() {
        roots.add(certificate).map_err(|error| {
            TlsError::Configuration(format!("invalid root certificate: {error}"))
        })?;
    }
    let verifier = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .map_err(|error| TlsError::Configuration(error.to_string()))?;
    Ok(Some(verifier))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Control,
    Data,
}

struct Verifier {
    chain: Option<Arc<dyn ServerCertVerifier>>,
    pinned: Vec<Fingerprint>,
    data_certificate_must_match: bool,
    provider: Arc<CryptoProvider>,
    shared: Arc<Shared>,
}

impl Verifier {
    fn reject(&self, certificate: &[u8], reason: String) -> rustls::Error {
        *lock(&self.shared.rejected) = Some((certificate.to_vec(), reason.clone()));
        rustls::Error::General(reason)
    }
}

impl fmt::Debug for Verifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Verifier").finish_non_exhaustive()
    }
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let der = end_entity.as_ref();
        let role = *lock(&self.shared.role);

        if role == Role::Data {
            let control = lock(&self.shared.control_certificate).clone();
            if control.as_deref() == Some(der) {
                return Ok(ServerCertVerified::assertion());
            }
            if self.data_certificate_must_match {
                let reason = "the data connection presented a different certificate from the control connection";
                return Err(self.reject(der, reason.to_owned()));
            }
        }

        let accepted = if self.pinned.contains(&Fingerprint::of(der)) {
            Ok(())
        } else {
            match &self.chain {
                Some(chain) => chain
                    .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
                    .map(drop)
                    .map_err(|error| error.to_string()),
                None => Err("the certificate is not among those approved for this site".to_owned()),
            }
        };

        match accepted {
            Ok(()) => {
                if role == Role::Control {
                    *lock(&self.shared.control_certificate) = Some(der.to_vec());
                }
                Ok(ServerCertVerified::assertion())
            }
            Err(reason) => Err(self.reject(der, reason)),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Locks a mutex whose contents stay valid even if a holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The cryptography every TLS connection of the program is made with, for
/// whatever else in the program speaks TLS to use the same.
#[must_use]
pub fn crypto_provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};

    use rustls::{AlertDescription, PeerIncompatible};

    use super::is_outdated;

    #[test]
    fn a_server_with_nothing_in_common_is_told_from_other_failures() {
        let failed = |error: rustls::Error| Error::new(ErrorKind::InvalidData, error);
        for alert in [
            AlertDescription::HandshakeFailure,
            AlertDescription::ProtocolVersion,
            AlertDescription::InsufficientSecurity,
        ] {
            assert!(
                is_outdated(&failed(rustls::Error::AlertReceived(alert))),
                "{alert:?}"
            );
        }
        assert!(is_outdated(&failed(rustls::Error::PeerIncompatible(
            PeerIncompatible::ServerDoesNotSupportTls12Or13
        ))));

        // What a server that does not speak TLS at all looks like, a refused
        // certificate, a dropped connection: none of these is cured by
        // older encryption.
        assert!(!is_outdated(&failed(rustls::Error::AlertReceived(
            AlertDescription::BadCertificate
        ))));
        assert!(!is_outdated(&failed(rustls::Error::InvalidMessage(
            rustls::InvalidMessage::InvalidContentType
        ))));
        assert!(!is_outdated(&Error::from(ErrorKind::UnexpectedEof)));
    }
}
