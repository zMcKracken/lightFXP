// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure FTP protocol layer: reply, FEAT and listing parsers. No I/O.
//!
//! Nothing in this crate touches the network or the clock. Every function
//! takes bytes a server sent and returns a value or an error, which is what
//! makes the crate cheap to test exhaustively and to fuzz: all of its input
//! is controlled by the remote side and must be treated as hostile.

pub mod addr;
pub mod feat;
pub mod line;
pub mod listing;
pub mod reply;
pub mod server;
pub mod xdupe;

pub use addr::{
    DataAddrError, epsv_from_reply, format_eprt, format_port, parse_epsv, parse_pasv,
    pasv_from_reply,
};
pub use feat::{Features, MlstFact};
pub use line::{LineBuffer, LineError};
pub use listing::{
    Entry, EntryKind, ListLine, ListingTime, MlsdLine, Precision, TimeOfDay, parse_list_line,
    parse_mlsd_line, parse_timestamp,
};
pub use reply::{Reply, ReplyClass, ReplyCode, ReplyError, ReplyLimits, ReplyParser};
pub use server::{ServerKind, SetModificationTime};
pub use xdupe::{XdupeMode, dupe_names};
