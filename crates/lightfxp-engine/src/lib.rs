// SPDX-License-Identifier: GPL-3.0-or-later

//! Transfer engine: queue, rules, FXP orchestration, relay.

pub mod ascii;
pub mod decide;
pub mod fxp;
pub mod limit;
pub mod link;
pub mod measure;
pub mod queue;
pub mod runner;
pub mod search;
pub mod service;
pub mod spec;

pub use fxp::{FxpError, FxpOptions, FxpOutcome, SecureMethod, Side, Unprotectable};
/// How an SFTP site is logged in to; part of a [`ConnectionSpec`].
pub use lightfxp_sftp::Login;
pub use lightfxp_sftp::{available_ciphers, available_macs};
pub use link::{Link, LinkError, Remote};
pub use queue::{Item, Move, Name, Place, Position, Queue, Work};
pub use runner::Answer;
pub use service::{
    Engine, Event, ItemState, ItemView, LogKind, PaneId, PaneSecurity, Request, Schedule,
    TransferKind, Wake, tls_backend,
};
pub use spec::{
    ConnectionSpec, Credentials, LEGACY_TLS_AVAILABLE, LegacyTls, Protection, SftpSpec, SpecError,
};
