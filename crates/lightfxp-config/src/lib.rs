// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings, site manager storage and the secrets vault.
//!
//! Every option FlashFXP offers has a typed key here. Per-site options exist
//! at three levels (everything, a group of sites, one site) and are resolved
//! by folding the narrower levels onto the wider ones.

#[macro_use]
mod macros;
#[macro_use]
pub mod describe;

pub mod address;
pub mod choices;
pub mod commands;
pub mod keeper;
pub mod rules;
pub mod settings;
pub mod site_options;
pub mod sites;
pub mod storage;
pub mod vault;

pub use address::{Scheme, Site, SiteError};
pub use commands::{CommandBook, CustomCommand};
pub use describe::{Describe, Described, Kind};
pub use settings::{SCHEMA_VERSION, Settings};
pub use site_options::{SiteOptions, SiteOverrides, resolve};
pub use sites::{Bookmark, Group, SiteBook, SiteBookError, SiteEntry};
pub use storage::{StorageError, Store};
pub use vault::{KdfParameters, Vault, VaultError};
