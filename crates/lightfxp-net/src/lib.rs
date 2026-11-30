// SPDX-License-Identifier: GPL-3.0-or-later

//! Connection layer: DNS, proxies, TLS backends, ident, rate limiting.
//!
//! Everything a session needs to reach a server and protect the connection,
//! independent of the protocol spoken over it.

pub mod ident;
pub mod proxy;
pub mod stream;
pub mod tls;

pub use ident::{IdentServer, Identity};
pub use proxy::{ProxyError, Tunnel, TunnelKind};
pub use stream::{BoxStream, Lender, LenientEof, Lent, Stream, lend};
pub use tls::rustls_backend::{RustlsSession, crypto_provider};
pub use tls::{
    Fingerprint, Secured, TlsError, TlsFuture, TlsInfo, TlsSession, TlsVersion, TrustPolicy,
    certificates_from_pem,
};
