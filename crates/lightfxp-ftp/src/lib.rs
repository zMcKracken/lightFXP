// SPDX-License-Identifier: GPL-3.0-or-later

//! Asynchronous FTP/FTPS session.
//!
//! A [`Session`] owns one control connection and opens data connections as
//! transfers need them. Everything said on the control connection is reported
//! to an [`Observer`], which is how the interface shows the dialogue with the
//! server.

pub mod command;
pub mod control;
pub mod error;
pub mod proxy;
pub mod session;

pub use command::Command;
pub use control::{ControlChannel, Observer, Silent};
pub use error::FtpError;
pub use lightfxp_net::{BoxStream, Stream};
pub use proxy::{Destination, FtpProxy, FtpProxyKind};
pub use session::{
    AuthMechanism, DataMode, ExtendedPassive, ListMethod, Listing, PassiveAddress, Pret, Security,
    Session, SessionOptions, TransferType, UploadResume,
};
