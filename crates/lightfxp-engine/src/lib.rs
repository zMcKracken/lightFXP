// SPDX-License-Identifier: GPL-3.0-or-later

//! Transfer engine: queue, rules, FXP orchestration, relay.

pub mod ascii;
pub mod decide;
pub mod fxp;
pub mod limit;
pub mod queue;
pub mod runner;
pub mod service;
pub mod spec;

pub use fxp::{FxpError, FxpOptions, FxpOutcome, SecureMethod, Side, Unprotectable};
pub use queue::{Item, Move, Name, Place, Position, Queue, Work};
pub use runner::Answer;
pub use service::{
    Engine, Event, ItemState, ItemView, LogKind, PaneId, PaneSecurity, Request, TransferKind, Wake,
};
pub use spec::{
    ConnectionSpec, Credentials, LEGACY_TLS_AVAILABLE, LegacyTls, Protection, SpecError,
};
