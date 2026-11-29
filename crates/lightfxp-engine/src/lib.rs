// SPDX-License-Identifier: GPL-3.0-or-later

//! Transfer engine: queue, rules, FXP orchestration, relay.

pub mod decide;
pub mod fxp;
pub mod limit;
pub mod queue;
pub mod service;
pub mod spec;

pub use fxp::{FxpError, FxpOptions, FxpOutcome, SecureMethod, Side, Unprotectable};
pub use service::{Engine, Event, LogKind, PaneId, PaneSecurity, Request, TransferKind, Wake};
pub use spec::{ConnectionSpec, Credentials, Protection, SpecError};
