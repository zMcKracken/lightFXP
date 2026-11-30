// SPDX-License-Identifier: GPL-3.0-or-later

//! The site book: what the Site Manager shows and edits.
//!
//! Sites live in groups, groups nest. A group and a site can each override
//! the per-site options; [`SiteBook::options_for`] folds them together. The
//! file is readable text and never holds a password: secrets are in the
//! [`crate::vault`], under names that start with the site's identifier.

use serde::{Deserialize, Serialize};

use crate::address::{self, Scheme, Site};
use crate::choices::{BookmarkSync, ConnectionType, LoginType, ProxyChoice, TimeZone};
use crate::site_options::{SiteOptions, SiteOverrides, resolve};

structured!(Vec<Bookmark>, SiteOverrides);

/// The layout version of the sites file.
pub const SITES_SCHEMA_VERSION: u32 = 1;

section! {
    /// FlashFXP "Bookmarks" tab: one folder bookmark of a site.
    Bookmark {
        /// FlashFXP "Caption".
        caption: String = String::new(),
        /// FlashFXP "Remote Path".
        remote_path: String = String::new(),
        /// FlashFXP "Local Path".
        local_path: String = String::new(),
        /// FlashFXP "Synchronized Browsing".
        synchronized: BookmarkSync = BookmarkSync::Default,
    }
}

section! {
    /// One site: the "General" tab of the Site Manager plus its overrides.
    SiteEntry {
        /// What secrets and statistics are filed under. Never shown, never reused.
        id: String = String::new(),
        /// FlashFXP "Site Name".
        name: String = String::new(),
        /// The group the site is in, outermost first. Empty for the top level.
        group: Vec<String> = Vec::new(),
        /// FlashFXP "Connection Type".
        connection: ConnectionType = ConnectionType::FtpExplicitTls,
        /// FlashFXP "Address" and the "IP Address" dialog: one or more of
        /// `host`, `host:port` or `[IPv6]:port`, tried in turn.
        addresses: Vec<String> = Vec::new(),
        /// FlashFXP "Port", for the addresses that name none. Zero for the
        /// connection type's usual port.
        port: u16 = 0,
        /// Which address is tried first: the one selected in the address field.
        start_at: usize = 0,
        /// FlashFXP "Login Type".
        login: LoginType = LoginType::Normal,
        /// FlashFXP "User Name". Empty asks at login.
        user: String = String::new(),
        /// FlashFXP "Private Key": the name of a key in the key manager.
        private_key: String = String::new(),
        /// FlashFXP "Client Certificate": the name of a certificate in the key manager.
        client_certificate: String = String::new(),
        /// FlashFXP "Account", sent with `ACCT` when the server asks.
        account: String = String::new(),
        /// FlashFXP "Remote Path".
        remote_path: String = String::new(),
        /// FlashFXP "Local Path".
        local_path: String = String::new(),
        /// FlashFXP "Proxy Server".
        proxy: ProxyChoice = ProxyChoice::Global,
        /// FlashFXP "Time Zone".
        time_zone: TimeZone = TimeZone::Auto,
        /// FlashFXP "Notes".
        notes: String = String::new(),
        /// FlashFXP custom commands on login, one per entry, sent as typed.
        login_commands: Vec<String> = Vec::new(),
        /// FlashFXP "Bookmarks" tab.
        bookmarks: Vec<Bookmark> = Vec::new(),
        /// FlashFXP "Server Certificate": SHA-256 fingerprints accepted for
        /// this site. "Reset" empties the list.
        trusted_certificates: Vec<String> = Vec::new(),
        /// SSH host keys accepted for this site, as `algorithm fingerprint`.
        trusted_host_keys: Vec<String> = Vec::new(),
        /// FlashFXP "Disable Site": hidden from the connect menu.
        disabled: bool = false,
        /// The options this site sets for itself.
        options: SiteOverrides = SiteOverrides::default(),
    }
}

/// A group of sites. Groups that no entry describes still exist when a site
/// names them; an entry is needed only to carry options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    /// The names from the top level down to this group.
    pub path: Vec<String>,
    /// The options this group sets for the sites inside it.
    #[serde(skip_serializing_if = "SiteOverrides::is_empty")]
    pub options: SiteOverrides,
}

/// Why a change to the site book was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SiteBookError {
    /// There is no site with that identifier.
    #[error("no such site")]
    NoSuchSite,
    /// There is no group with that path.
    #[error("no such group")]
    NoSuchGroup,
    /// Names are how people tell things apart, so they cannot be empty.
    #[error("the name cannot be empty")]
    EmptyName,
    /// Two sites, or two groups, of the same name in the same place.
    #[error("`{0}` already exists there")]
    Duplicate(String),
    /// A group cannot be moved inside itself.
    #[error("a group cannot be moved inside itself")]
    InsideItself,
}

/// Every site and group, plus the recent quick connections.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteBook {
    /// The layout version of the file this was read from.
    pub schema: u32,
    /// The groups, in the order shown.
    pub groups: Vec<Group>,
    /// The sites, in the order shown within their group.
    pub sites: Vec<SiteEntry>,
    /// FlashFXP "Quick Connect" entries: recent addresses, newest first.
    pub quick_connect: Vec<SiteEntry>,
}

impl SiteEntry {
    /// A new site with a fresh identifier.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self {
            id: new_id(),
            name: name.to_owned(),
            ..Self::default()
        }
    }

    /// A site from an address typed in the quick-connect box, and the
    /// password the address carried, to be put in the vault or used once.
    #[must_use]
    pub fn from_address(site: &Site) -> (Self, Option<String>) {
        let connection = match site.scheme {
            Scheme::Plain => ConnectionType::Ftp,
            Scheme::ExplicitTls => ConnectionType::FtpExplicitTls,
            Scheme::ImplicitTls => ConnectionType::FtpImplicit,
            Scheme::Sftp => ConnectionType::Sftp,
        };
        let host = if site.host.contains(':') {
            format!("[{}]", site.host)
        } else {
            site.host.clone()
        };
        let anonymous = site.user == "anonymous" && site.password.is_none();
        let entry = Self {
            name: site.host.clone(),
            connection,
            addresses: vec![host],
            port: if site.port == connection.default_port() {
                0
            } else {
                site.port
            },
            login: if anonymous {
                LoginType::Anonymous
            } else {
                LoginType::Normal
            },
            user: if anonymous {
                String::new()
            } else {
                site.user.clone()
            },
            remote_path: String::from_utf8_lossy(&site.path).into_owned(),
            ..Self::named("")
        };
        (entry, site.password.clone())
    }

    /// The port used by addresses that name none.
    #[must_use]
    pub fn default_port(&self) -> u16 {
        if self.port == 0 {
            self.connection.default_port()
        } else {
            self.port
        }
    }

    /// Where to connect: host and port of every address, starting from the
    /// selected one and wrapping round. Entries that cannot be read are left out.
    #[must_use]
    pub fn endpoints(&self) -> Vec<(String, u16)> {
        let count = self.addresses.len();
        let start = if count == 0 { 0 } else { self.start_at % count };
        self.addresses
            .iter()
            .cycle()
            .skip(start)
            .take(count)
            .filter_map(|text| parse_endpoint(text, self.default_port()))
            .collect()
    }

    /// The name of this site's password in the vault.
    #[must_use]
    pub fn password_key(&self) -> String {
        format!("{}password", self.secret_prefix())
    }

    /// The name in the vault of the private key this site logs in with:
    /// keys belong to the key manager, not to one site, so that several
    /// sites can share one.
    #[must_use]
    pub fn private_key_secret(&self) -> Option<String> {
        let name = self.private_key.trim();
        (!name.is_empty()).then(|| format!("key/{name}"))
    }

    /// What the names of all this site's secrets start with.
    #[must_use]
    pub fn secret_prefix(&self) -> String {
        format!("site/{}/", self.id)
    }

    /// The user name sent at login, given the e-mail address configured for
    /// anonymous logins. `None` when it has to be asked.
    #[must_use]
    pub fn login_user(&self) -> Option<&str> {
        match self.login {
            LoginType::Anonymous => Some("anonymous"),
            _ if self.user.is_empty() => None,
            _ => Some(&self.user),
        }
    }

    /// Whether the password comes from the vault, as opposed to being asked
    /// every time, replaced by the e-mail address, or not used at all.
    #[must_use]
    pub fn stores_password(&self) -> bool {
        matches!(self.login, LoginType::Normal | LoginType::Key)
    }

    /// FlashFXP "Copy to Clipboard as URL". The prefix follows the
    /// connection type; the user name and the password are included only
    /// when asked for, and are percent-encoded.
    #[must_use]
    pub fn url(&self, with_user: bool, password: Option<&str>) -> String {
        use std::fmt::Write as _;
        let scheme = match self.connection {
            ConnectionType::Ftp => "ftp",
            ConnectionType::FtpExplicitTls | ConnectionType::FtpExplicitSsl => "ftpes",
            ConnectionType::FtpImplicit => "ftps",
            ConnectionType::Sftp => "sftp",
        };
        let mut url = format!("{scheme}://");
        if with_user && let Some(user) = self.login_user() {
            url.push_str(&address::encode(user.as_bytes()).replace('/', "%2F"));
            if let Some(password) = password {
                url.push(':');
                url.push_str(&address::encode(password.as_bytes()).replace('/', "%2F"));
            }
            url.push('@');
        }
        if let Some((host, port)) = self.endpoints().into_iter().next() {
            if host.contains(':') {
                let _ = write!(url, "[{host}]");
            } else {
                url.push_str(&host);
            }
            if port != self.connection.default_port() {
                let _ = write!(url, ":{port}");
            }
        }
        if !self.remote_path.is_empty() {
            if !self.remote_path.starts_with('/') {
                url.push('/');
            }
            url.push_str(&address::encode(self.remote_path.as_bytes()));
        }
        url
    }

    /// Whether `text` occurs in what the Site Manager's search bar looks at.
    #[must_use]
    pub fn matches_search(&self, text: &str) -> bool {
        let needle = text.to_lowercase();
        needle.is_empty()
            || [&self.name, &self.user, &self.notes]
                .into_iter()
                .chain(&self.addresses)
                .chain(&self.group)
                .any(|field| field.to_lowercase().contains(&needle))
    }
}

/// Reads `host`, `host:port`, `[IPv6]`, `[IPv6]:port` or a bare IPv6 address.
#[must_use]
pub fn parse_endpoint(text: &str, default_port: u16) -> Option<(String, u16)> {
    let text = text.trim();
    // A bare IPv6 address has several colons and no brackets: all host.
    if !text.starts_with('[') && text.matches(':').count() > 1 {
        return Some((text.to_owned(), default_port));
    }
    let (host, port) = address::split_host_port(text).ok()?;
    if host.is_empty() {
        return None;
    }
    let port = match port {
        Some(port) => port.parse().ok()?,
        None => default_port,
    };
    Some((host.to_owned(), port))
}

/// A random identifier: 128 bits in hexadecimal.
fn new_id() -> String {
    use std::fmt::Write as _;
    let mut bytes = [0u8; 16];
    // Without system randomness, fall back on the clock: identifiers only
    // have to be distinct, they are not secrets.
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        bytes = nanos.to_le_bytes();
    }
    bytes
        .iter()
        .fold(String::with_capacity(32), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

impl SiteBook {
    /// An empty book.
    #[must_use]
    pub fn new() -> Self {
        Self {
            schema: SITES_SCHEMA_VERSION,
            ..Self::default()
        }
    }

    /// Reads a book from the text of a sites file and repairs what a hand
    /// edit may have broken: see [`Self::repair`].
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        let mut book: Self = toml::from_str(text)?;
        book.repair();
        Ok(book)
    }

    /// The text of the sites file.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }

    /// Gives an identifier to sites without one or sharing one, removes
    /// group entries that are duplicated or have an empty name in their
    /// path, and brings `start_at` back in range.
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for site in self.sites.iter_mut().chain(&mut self.quick_connect) {
            if site.id.is_empty() || !seen.insert(site.id.clone()) {
                site.id = new_id();
                seen.insert(site.id.clone());
            }
            if site.start_at >= site.addresses.len() {
                site.start_at = 0;
            }
            site.group.retain(|name| !name.is_empty());
        }
        let mut paths = std::collections::HashSet::new();
        self.groups.retain(|group| {
            !group.path.is_empty()
                && group.path.iter().all(|name| !name.is_empty())
                && paths.insert(group.path.clone())
        });
    }

    // ---- Reading ---------------------------------------------------------

    /// The site with this identifier.
    #[must_use]
    pub fn site(&self, id: &str) -> Option<&SiteEntry> {
        self.sites.iter().find(|site| site.id == id)
    }

    /// The site with this identifier, to change it.
    pub fn site_mut(&mut self, id: &str) -> Option<&mut SiteEntry> {
        self.sites.iter_mut().find(|site| site.id == id)
    }

    /// The site of this name in this group.
    #[must_use]
    pub fn site_named(&self, group: &[String], name: &str) -> Option<&SiteEntry> {
        self.sites
            .iter()
            .find(|site| site.group == group && site.name == name)
    }

    /// Whether the group exists: it has an entry, or something is inside it.
    #[must_use]
    pub fn has_group(&self, path: &[String]) -> bool {
        path.is_empty()
            || self.groups.iter().any(|group| group.path.starts_with(path))
            || self.sites.iter().any(|site| site.group.starts_with(path))
    }

    /// The names of the groups directly inside `path`, in the order shown.
    #[must_use]
    pub fn groups_in(&self, path: &[String]) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        let deeper = self
            .groups
            .iter()
            .map(|group| &group.path)
            .chain(self.sites.iter().map(|site| &site.group));
        for candidate in deeper {
            if candidate.len() > path.len()
                && candidate.starts_with(path)
                && let Some(name) = candidate.get(path.len())
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        names
    }

    /// The sites directly inside `path`, in the order shown.
    pub fn sites_in<'a>(&'a self, path: &'a [String]) -> impl Iterator<Item = &'a SiteEntry> {
        self.sites.iter().filter(move |site| site.group == path)
    }

    /// The sites offered in the connect menu: the ones not disabled.
    pub fn connectable(&self) -> impl Iterator<Item = &SiteEntry> {
        self.sites.iter().filter(|site| !site.disabled)
    }

    /// The sites the search bar finds for `text`.
    pub fn search<'a>(&'a self, text: &'a str) -> impl Iterator<Item = &'a SiteEntry> {
        self.sites
            .iter()
            .filter(move |site| site.matches_search(text))
    }

    /// The options a group sets, if it sets any.
    #[must_use]
    pub fn group_options(&self, path: &[String]) -> Option<&SiteOverrides> {
        self.groups
            .iter()
            .find(|group| group.path == path)
            .map(|group| &group.options)
    }

    /// The options in effect for a site: the global ones, then those of each
    /// enclosing group from the outermost in, then the site's own.
    #[must_use]
    pub fn options_for(&self, global: &SiteOptions, site: &SiteEntry) -> SiteOptions {
        let groups = (1..=site.group.len())
            .filter_map(|depth| site.group.get(..depth))
            .filter_map(|path| self.group_options(path));
        resolve(global, groups, &site.options)
    }

    // ---- Sites -----------------------------------------------------------

    /// Adds a site and returns its identifier. A site without an identifier
    /// gets one; the name must be free in its group.
    pub fn add_site(&mut self, mut site: SiteEntry) -> Result<String, SiteBookError> {
        if site.name.trim().is_empty() {
            return Err(SiteBookError::EmptyName);
        }
        if self.site_named(&site.group, &site.name).is_some() {
            return Err(SiteBookError::Duplicate(site.name));
        }
        if site.id.is_empty() || self.site(&site.id).is_some() {
            site.id = new_id();
        }
        let id = site.id.clone();
        self.sites.push(site);
        Ok(id)
    }

    /// Replaces a site with an edited copy of itself.
    pub fn update_site(&mut self, site: SiteEntry) -> Result<(), SiteBookError> {
        if site.name.trim().is_empty() {
            return Err(SiteBookError::EmptyName);
        }
        if self
            .site_named(&site.group, &site.name)
            .is_some_and(|other| other.id != site.id)
        {
            return Err(SiteBookError::Duplicate(site.name));
        }
        let slot = self.site_mut(&site.id).ok_or(SiteBookError::NoSuchSite)?;
        *slot = site;
        Ok(())
    }

    /// FlashFXP "Delete". The caller removes the site's secrets from the
    /// vault: their names start with [`SiteEntry::secret_prefix`].
    pub fn remove_site(&mut self, id: &str) -> Result<SiteEntry, SiteBookError> {
        let index = self
            .sites
            .iter()
            .position(|site| site.id == id)
            .ok_or(SiteBookError::NoSuchSite)?;
        Ok(self.sites.remove(index))
    }

    /// FlashFXP "Rename".
    pub fn rename_site(&mut self, id: &str, name: &str) -> Result<(), SiteBookError> {
        let mut site = self.site(id).ok_or(SiteBookError::NoSuchSite)?.clone();
        name.clone_into(&mut site.name);
        self.update_site(site)
    }

    /// FlashFXP "Move to...".
    pub fn move_site(&mut self, id: &str, group: &[String]) -> Result<(), SiteBookError> {
        if !self.has_group(group) {
            return Err(SiteBookError::NoSuchGroup);
        }
        let mut site = self.site(id).ok_or(SiteBookError::NoSuchSite)?.clone();
        site.group = group.to_vec();
        self.update_site(site)
    }

    /// FlashFXP "Copy": a duplicate with the same settings and bookmarks,
    /// placed right after the original. Returns the copy's identifier; the
    /// caller copies the secrets.
    pub fn duplicate_site(&mut self, id: &str) -> Result<String, SiteBookError> {
        let index = self
            .sites
            .iter()
            .position(|site| site.id == id)
            .ok_or(SiteBookError::NoSuchSite)?;
        let mut copy = self
            .sites
            .get(index)
            .ok_or(SiteBookError::NoSuchSite)?
            .clone();
        copy.id = new_id();
        let base = copy.name.clone();
        let mut number = 2;
        while self.site_named(&copy.group, &copy.name).is_some() {
            copy.name = format!("{base} ({number})");
            number += 1;
        }
        let new = copy.id.clone();
        self.sites.insert(index + 1, copy);
        Ok(new)
    }

    /// FlashFXP "Disable Site".
    pub fn set_disabled(&mut self, id: &str, disabled: bool) -> Result<(), SiteBookError> {
        self.site_mut(id).ok_or(SiteBookError::NoSuchSite)?.disabled = disabled;
        Ok(())
    }

    // ---- Groups ----------------------------------------------------------

    /// FlashFXP "New > Group". The parent must exist.
    pub fn add_group(&mut self, path: &[String]) -> Result<(), SiteBookError> {
        let (name, parent) = path.split_last().ok_or(SiteBookError::EmptyName)?;
        if name.trim().is_empty() {
            return Err(SiteBookError::EmptyName);
        }
        if !self.has_group(parent) {
            return Err(SiteBookError::NoSuchGroup);
        }
        if self.has_group(path) {
            return Err(SiteBookError::Duplicate(name.clone()));
        }
        self.groups.push(Group {
            path: path.to_vec(),
            options: SiteOverrides::default(),
        });
        Ok(())
    }

    /// Sets the options of a group.
    pub fn set_group_options(
        &mut self,
        path: &[String],
        options: SiteOverrides,
    ) -> Result<(), SiteBookError> {
        if path.is_empty() || !self.has_group(path) {
            return Err(SiteBookError::NoSuchGroup);
        }
        match self.groups.iter_mut().find(|group| group.path == path) {
            Some(group) => group.options = options,
            None => self.groups.push(Group {
                path: path.to_vec(),
                options,
            }),
        }
        Ok(())
    }

    /// FlashFXP "Rename" on a group: everything inside follows.
    pub fn rename_group(&mut self, path: &[String], name: &str) -> Result<(), SiteBookError> {
        let (_, parent) = path.split_last().ok_or(SiteBookError::NoSuchGroup)?;
        let mut renamed = parent.to_vec();
        renamed.push(name.to_owned());
        self.relocate_group(path, &renamed)
    }

    /// Moves a group, with everything inside, into another group.
    pub fn move_group(&mut self, path: &[String], into: &[String]) -> Result<(), SiteBookError> {
        let name = path.last().ok_or(SiteBookError::NoSuchGroup)?;
        if into.starts_with(path) {
            return Err(SiteBookError::InsideItself);
        }
        if !self.has_group(into) {
            return Err(SiteBookError::NoSuchGroup);
        }
        let mut moved = into.to_vec();
        moved.push(name.clone());
        self.relocate_group(path, &moved)?;
        // In its new place the group is shown last.
        let (inside, others): (Vec<Group>, Vec<Group>) = std::mem::take(&mut self.groups)
            .into_iter()
            .partition(|group| group.path.starts_with(&moved));
        self.groups = others.into_iter().chain(inside).collect();
        Ok(())
    }

    fn relocate_group(&mut self, from: &[String], to: &[String]) -> Result<(), SiteBookError> {
        if from.is_empty() || !self.has_group(from) {
            return Err(SiteBookError::NoSuchGroup);
        }
        let name = to.last().ok_or(SiteBookError::EmptyName)?;
        if name.trim().is_empty() {
            return Err(SiteBookError::EmptyName);
        }
        if from == to {
            return Ok(());
        }
        if self.has_group(to) {
            return Err(SiteBookError::Duplicate(name.clone()));
        }
        let rebase = |path: &mut Vec<String>| {
            if path.starts_with(from) {
                let tail = path.split_off(from.len());
                *path = to.iter().cloned().chain(tail).collect();
            }
        };
        self.groups
            .iter_mut()
            .for_each(|group| rebase(&mut group.path));
        self.sites
            .iter_mut()
            .for_each(|site| rebase(&mut site.group));
        // A group that existed only through an entry must keep existing.
        if !self.has_group(to) {
            self.groups.push(Group {
                path: to.to_vec(),
                options: SiteOverrides::default(),
            });
        }
        Ok(())
    }

    /// FlashFXP "Delete" on a group: everything inside goes too. Returns the
    /// removed sites, so the caller can remove their secrets.
    pub fn remove_group(&mut self, path: &[String]) -> Result<Vec<SiteEntry>, SiteBookError> {
        if path.is_empty() || !self.has_group(path) {
            return Err(SiteBookError::NoSuchGroup);
        }
        self.groups.retain(|group| !group.path.starts_with(path));
        let (removed, kept) = std::mem::take(&mut self.sites)
            .into_iter()
            .partition(|site| site.group.starts_with(path));
        self.sites = kept;
        Ok(removed)
    }

    // ---- Quick connect ---------------------------------------------------

    /// Remembers a quick connection, newest first, at most `limit` of them.
    /// An entry for the same user and addresses is replaced, keeping its
    /// identifier so a remembered password stays attached. Returns the
    /// identifier and the entries that fell off the end, whose secrets the
    /// caller removes.
    pub fn remember_quick_connect(
        &mut self,
        mut entry: SiteEntry,
        limit: usize,
    ) -> (String, Vec<SiteEntry>) {
        let same = |other: &SiteEntry| {
            other.addresses == entry.addresses
                && other.user == entry.user
                && other.port == entry.port
                && other.connection == entry.connection
        };
        if let Some(index) = self.quick_connect.iter().position(same) {
            entry.id = self.quick_connect.remove(index).id;
        }
        if entry.id.is_empty() {
            entry.id = new_id();
        }
        let id = entry.id.clone();
        self.quick_connect.insert(0, entry);
        let dropped = if self.quick_connect.len() > limit {
            self.quick_connect.split_off(limit)
        } else {
            Vec::new()
        };
        (id, dropped)
    }

    /// FlashFXP "Copy to Site Manager" on a quick-connect entry: it becomes
    /// a site, keeping its identifier and so its remembered password.
    pub fn promote_quick_connect(
        &mut self,
        id: &str,
        group: &[String],
    ) -> Result<String, SiteBookError> {
        let index = self
            .quick_connect
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(SiteBookError::NoSuchSite)?;
        let mut site = self
            .quick_connect
            .get(index)
            .ok_or(SiteBookError::NoSuchSite)?
            .clone();
        site.group = group.to_vec();
        let base = site.name.clone();
        let mut number = 2;
        while self.site_named(&site.group, &site.name).is_some() {
            site.name = format!("{base} ({number})");
            number += 1;
        }
        let id = self.add_site(site)?;
        self.quick_connect.remove(index);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choices::{DataMode, ListCommand};

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn site(name: &str, group: &[&str]) -> SiteEntry {
        SiteEntry {
            group: path(group),
            addresses: vec![format!("{name}.example.org")],
            ..SiteEntry::named(name)
        }
    }

    fn book() -> SiteBook {
        let mut book = SiteBook::new();
        book.add_group(&path(&["Work"])).unwrap();
        book.add_group(&path(&["Work", "Clients"])).unwrap();
        book.add_group(&path(&["Home"])).unwrap();
        book.add_site(site("alpha", &[])).unwrap();
        book.add_site(site("beta", &["Work"])).unwrap();
        book.add_site(site("gamma", &["Work", "Clients"])).unwrap();
        book.add_site(site("delta", &["Work", "Clients"])).unwrap();
        book
    }

    #[test]
    fn identifiers_are_distinct_and_well_formed() {
        let ids: std::collections::HashSet<String> = (0..200).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 200);
        assert!(
            ids.iter()
                .all(|id| id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
        );
    }

    #[test]
    fn endpoints_are_read_in_every_documented_form() {
        assert_eq!(parse_endpoint("host", 21), Some(("host".to_owned(), 21)));
        assert_eq!(
            parse_endpoint(" host:2121 ", 21),
            Some(("host".to_owned(), 2121))
        );
        assert_eq!(
            parse_endpoint("10.0.0.1:990", 21),
            Some(("10.0.0.1".to_owned(), 990))
        );
        assert_eq!(
            parse_endpoint("[2001:db8::1]:2121", 21),
            Some(("2001:db8::1".to_owned(), 2121))
        );
        assert_eq!(
            parse_endpoint("[2001:db8::1]", 21),
            Some(("2001:db8::1".to_owned(), 21))
        );
        assert_eq!(
            parse_endpoint("2001:db8::1", 21),
            Some(("2001:db8::1".to_owned(), 21))
        );
        assert_eq!(parse_endpoint("", 21), None);
        assert_eq!(parse_endpoint(":21", 21), None);
        assert_eq!(parse_endpoint("host:port", 21), None);
        assert_eq!(parse_endpoint("host:70000", 21), None);
        assert_eq!(parse_endpoint("[::1", 21), None);
    }

    #[test]
    fn the_port_defaults_follow_the_connection_type() {
        let mut entry = site("s", &[]);
        for (connection, port) in [
            (ConnectionType::Ftp, 21),
            (ConnectionType::FtpExplicitTls, 21),
            (ConnectionType::FtpExplicitSsl, 21),
            (ConnectionType::FtpImplicit, 990),
            (ConnectionType::Sftp, 22),
        ] {
            entry.connection = connection;
            assert_eq!(
                entry.endpoints(),
                [("s.example.org".to_owned(), port)],
                "{connection:?}"
            );
        }
        entry.port = 1337;
        assert_eq!(entry.endpoints(), [("s.example.org".to_owned(), 1337)]);
    }

    #[test]
    fn a_bouncer_list_starts_at_the_selected_address_and_wraps() {
        let mut entry = site("s", &[]);
        entry.port = 1337;
        entry.addresses = path(&[
            "bnc1.example.org",
            "bnc2.example.org:2000",
            "not a host:x",
            "[2001:db8::3]:3000",
        ]);
        let hosts = |entry: &SiteEntry| {
            entry
                .endpoints()
                .into_iter()
                .map(|(host, port)| format!("{host}|{port}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            hosts(&entry),
            [
                "bnc1.example.org|1337",
                "bnc2.example.org|2000",
                "2001:db8::3|3000"
            ]
        );
        entry.start_at = 1;
        assert_eq!(
            hosts(&entry),
            [
                "bnc2.example.org|2000",
                "2001:db8::3|3000",
                "bnc1.example.org|1337"
            ]
        );
        entry.start_at = 3;
        assert_eq!(
            hosts(&entry),
            [
                "2001:db8::3|3000",
                "bnc1.example.org|1337",
                "bnc2.example.org|2000"
            ]
        );
        entry.start_at = 99;
        assert_eq!(
            hosts(&entry).len(),
            3,
            "an out-of-range start still tries everything"
        );
        entry.addresses.clear();
        assert!(entry.endpoints().is_empty());
    }

    #[test]
    fn login_types() {
        let mut entry = site("s", &[]);
        entry.user = "me".to_owned();
        let expectations = [
            (LoginType::Normal, Some("me"), true),
            (LoginType::Anonymous, Some("anonymous"), false),
            (LoginType::Prompt, Some("me"), false),
            (LoginType::Key, Some("me"), true),
            (LoginType::Agent, Some("me"), false),
        ];
        assert_eq!(expectations.len(), LoginType::ALL.len());
        for (login, user, stores) in expectations {
            entry.login = login;
            assert_eq!(entry.login_user(), user, "{login:?}");
            assert_eq!(entry.stores_password(), stores, "{login:?}");
        }
        entry.user.clear();
        entry.login = LoginType::Normal;
        assert_eq!(
            entry.login_user(),
            None,
            "a blank user name is asked at login"
        );
    }

    #[test]
    fn secrets_are_filed_under_the_identifier() {
        let entry = SiteEntry {
            id: "abc".to_owned(),
            ..SiteEntry::default()
        };
        assert_eq!(entry.password_key(), "site/abc/password");
        assert!(entry.password_key().starts_with(&entry.secret_prefix()));
    }

    #[test]
    fn copy_as_url() {
        let mut entry = site("s", &[]);
        entry.user = "me@work".to_owned();
        entry.remote_path = "/pub/new files".to_owned();
        assert_eq!(
            entry.url(false, None),
            "ftpes://s.example.org/pub/new%20files"
        );
        assert_eq!(
            entry.url(true, None),
            "ftpes://me%40work@s.example.org/pub/new%20files"
        );
        assert_eq!(
            entry.url(true, Some("p:a/s@s")),
            "ftpes://me%40work:p%3Aa%2Fs%40s@s.example.org/pub/new%20files"
        );

        for (connection, prefix) in [
            (ConnectionType::Ftp, "ftp://"),
            (ConnectionType::FtpExplicitTls, "ftpes://"),
            (ConnectionType::FtpExplicitSsl, "ftpes://"),
            (ConnectionType::FtpImplicit, "ftps://"),
            (ConnectionType::Sftp, "sftp://"),
        ] {
            entry.connection = connection;
            assert!(entry.url(false, None).starts_with(prefix), "{connection:?}");
        }

        entry.connection = ConnectionType::FtpImplicit;
        entry.port = 990;
        assert!(
            entry.url(false, None).starts_with("ftps://s.example.org/"),
            "the usual port is left out"
        );
        entry.port = 1337;
        entry.addresses = vec!["2001:db8::1".to_owned()];
        entry.remote_path = "incoming".to_owned();
        assert_eq!(entry.url(false, None), "ftps://[2001:db8::1]:1337/incoming");
    }

    #[test]
    fn a_url_made_from_a_site_parses_back_to_the_same_site() {
        let mut entry = site("s", &[]);
        entry.user = "me".to_owned();
        entry.port = 2121;
        entry.remote_path = "/a b/c".to_owned();
        let parsed = Site::parse(&entry.url(true, Some("p@ss:w/rd"))).unwrap();
        let (back, password) = SiteEntry::from_address(&parsed);
        assert_eq!(password.as_deref(), Some("p@ss:w/rd"));
        assert_eq!(back.endpoints(), entry.endpoints());
        assert_eq!(
            (back.user, back.remote_path, back.connection),
            (entry.user, entry.remote_path, entry.connection)
        );
    }

    #[test]
    fn sites_from_typed_addresses() {
        let (entry, password) = SiteEntry::from_address(&Site::parse("ftp://host").unwrap());
        assert_eq!(entry.login, LoginType::Anonymous);
        assert_eq!(entry.connection, ConnectionType::Ftp);
        assert_eq!(entry.port, 0, "the usual port is not written down");
        assert_eq!(entry.endpoints(), [("host".to_owned(), 21)]);
        assert_eq!(password, None);
        assert_eq!(entry.id.len(), 32);

        let (entry, password) =
            SiteEntry::from_address(&Site::parse("ftps://u:p@[::1]:9990/x").unwrap());
        assert_eq!(entry.login, LoginType::Normal);
        assert_eq!(entry.connection, ConnectionType::FtpImplicit);
        assert_eq!(entry.endpoints(), [("::1".to_owned(), 9990)]);
        assert_eq!(entry.user, "u");
        assert_eq!(entry.remote_path, "/x");
        assert_eq!(password.as_deref(), Some("p"));

        let (entry, password) =
            SiteEntry::from_address(&Site::parse("sftp://u:p@ssh.example.org/home/u/").unwrap());
        assert_eq!(entry.connection, ConnectionType::Sftp);
        assert_eq!(entry.port, 0);
        assert_eq!(entry.endpoints(), [("ssh.example.org".to_owned(), 22)]);
        assert_eq!(password.as_deref(), Some("p"));

        // A private key is kept by name, apart from the site: several sites share one.
        assert_eq!(entry.private_key_secret(), None);
        let mut keyed = entry;
        keyed.private_key = " work ".to_owned();
        assert_eq!(keyed.private_key_secret().as_deref(), Some("key/work"));
    }

    #[test]
    fn the_tree() {
        let book = book();
        assert_eq!(book.groups_in(&[]), ["Work", "Home"]);
        assert_eq!(book.groups_in(&path(&["Work"])), ["Clients"]);
        assert!(book.groups_in(&path(&["Home"])).is_empty());
        let names = |group: &[&str]| {
            book.sites_in(&path(group))
                .map(|site| site.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["alpha"]);
        assert_eq!(names(&["Work"]), ["beta"]);
        assert_eq!(names(&["Work", "Clients"]), ["gamma", "delta"]);
        assert!(book.has_group(&[]));
        assert!(book.has_group(&path(&["Work", "Clients"])));
        assert!(!book.has_group(&path(&["Clients"])));
    }

    #[test]
    fn a_group_named_only_by_a_site_exists() {
        let mut book = SiteBook::new();
        book.add_site(site("x", &["Implied", "Deeper"])).unwrap();
        assert!(book.has_group(&path(&["Implied"])));
        assert_eq!(book.groups_in(&[]), ["Implied"]);
        assert_eq!(book.groups_in(&path(&["Implied"])), ["Deeper"]);
    }

    #[test]
    fn adding_sites() {
        let mut book = book();
        assert_eq!(
            book.add_site(site("beta", &["Work"])).unwrap_err(),
            SiteBookError::Duplicate("beta".to_owned())
        );
        assert_eq!(
            book.add_site(site(" ", &[])).unwrap_err(),
            SiteBookError::EmptyName
        );
        // The same name in another group is fine.
        let id = book.add_site(site("beta", &["Home"])).unwrap();
        assert_eq!(book.site(&id).unwrap().group, path(&["Home"]));
        // A clashing identifier is replaced rather than shared.
        let mut clash = site("other", &[]);
        clash.id.clone_from(&id);
        let other = book.add_site(clash).unwrap();
        assert_ne!(other, id);
    }

    #[test]
    fn renaming_moving_and_disabling_sites() {
        let mut book = book();
        let beta = book
            .site_named(&path(&["Work"]), "beta")
            .unwrap()
            .id
            .clone();
        let gamma = book
            .site_named(&path(&["Work", "Clients"]), "gamma")
            .unwrap()
            .id
            .clone();

        book.rename_site(&beta, "beta two").unwrap();
        assert_eq!(book.site(&beta).unwrap().name, "beta two");
        assert_eq!(
            book.rename_site(&gamma, "delta").unwrap_err(),
            SiteBookError::Duplicate("delta".to_owned())
        );
        assert_eq!(
            book.rename_site(&gamma, "").unwrap_err(),
            SiteBookError::EmptyName
        );
        assert_eq!(
            book.rename_site("nope", "x").unwrap_err(),
            SiteBookError::NoSuchSite
        );
        book.rename_site(&gamma, "gamma").unwrap();

        book.move_site(&gamma, &path(&["Home"])).unwrap();
        assert_eq!(book.site(&gamma).unwrap().group, path(&["Home"]));
        assert_eq!(
            book.move_site(&gamma, &path(&["Nowhere"])).unwrap_err(),
            SiteBookError::NoSuchGroup
        );
        book.move_site(&gamma, &[]).unwrap();
        assert!(book.site(&gamma).unwrap().group.is_empty());

        assert_eq!(book.connectable().count(), 4);
        book.set_disabled(&gamma, true).unwrap();
        assert_eq!(book.connectable().count(), 3);
        assert!(book.connectable().all(|site| site.id != gamma));
        book.set_disabled(&gamma, false).unwrap();
        assert_eq!(book.connectable().count(), 4);
    }

    #[test]
    fn duplicating_keeps_everything_but_the_identity() {
        let mut book = book();
        let beta = book
            .site_named(&path(&["Work"]), "beta")
            .unwrap()
            .id
            .clone();
        book.site_mut(&beta).unwrap().bookmarks.push(Bookmark {
            caption: "in".to_owned(),
            ..Bookmark::default()
        });
        book.site_mut(&beta).unwrap().options.data_mode = Some(DataMode::Active);

        let copy = book.duplicate_site(&beta).unwrap();
        let again = book.duplicate_site(&beta).unwrap();
        let (original, first, second) = (
            book.site(&beta).unwrap(),
            book.site(&copy).unwrap(),
            book.site(&again).unwrap(),
        );
        assert_eq!(first.name, "beta (2)");
        assert_eq!(second.name, "beta (3)");
        assert_ne!(first.id, original.id);
        assert_eq!(first.bookmarks, original.bookmarks);
        assert_eq!(first.options, original.options);
        assert_eq!(first.group, original.group);
        // The copies sit right after the original.
        let order: Vec<&str> = book
            .sites_in(&original.group)
            .map(|site| site.name.as_str())
            .collect();
        assert_eq!(order, ["beta", "beta (3)", "beta (2)"]);
    }

    #[test]
    fn removing_a_site() {
        let mut book = book();
        let beta = book
            .site_named(&path(&["Work"]), "beta")
            .unwrap()
            .id
            .clone();
        assert_eq!(book.remove_site(&beta).unwrap().name, "beta");
        assert_eq!(
            book.remove_site(&beta).unwrap_err(),
            SiteBookError::NoSuchSite
        );
        assert!(
            book.has_group(&path(&["Work"])),
            "the group has an entry of its own"
        );
    }

    #[test]
    fn groups() {
        let mut book = book();
        assert_eq!(
            book.add_group(&path(&["Work"])).unwrap_err(),
            SiteBookError::Duplicate("Work".to_owned())
        );
        assert_eq!(
            book.add_group(&path(&["Nowhere", "Sub"])).unwrap_err(),
            SiteBookError::NoSuchGroup
        );
        assert_eq!(
            book.add_group(&path(&[""])).unwrap_err(),
            SiteBookError::EmptyName
        );
        assert_eq!(book.add_group(&[]).unwrap_err(), SiteBookError::EmptyName);

        book.rename_group(&path(&["Work"]), "Office").unwrap();
        assert_eq!(book.groups_in(&[]), ["Office", "Home"]);
        assert_eq!(book.groups_in(&path(&["Office"])), ["Clients"]);
        assert_eq!(book.sites_in(&path(&["Office", "Clients"])).count(), 2);
        assert!(!book.has_group(&path(&["Work"])));
        assert_eq!(
            book.rename_group(&path(&["Office"]), "Home").unwrap_err(),
            SiteBookError::Duplicate("Home".to_owned())
        );
        assert_eq!(
            book.rename_group(&path(&["Office"]), " ").unwrap_err(),
            SiteBookError::EmptyName
        );
        assert_eq!(
            book.rename_group(&path(&["Gone"]), "x").unwrap_err(),
            SiteBookError::NoSuchGroup
        );
        book.rename_group(&path(&["Office"]), "Office").unwrap();

        book.move_group(&path(&["Office", "Clients"]), &path(&["Home"]))
            .unwrap();
        assert_eq!(book.groups_in(&path(&["Home"])), ["Clients"]);
        assert_eq!(book.sites_in(&path(&["Home", "Clients"])).count(), 2);
        assert!(
            book.has_group(&path(&["Office"])),
            "the emptied group is still there"
        );
        assert_eq!(
            book.move_group(&path(&["Home"]), &path(&["Home", "Clients"]))
                .unwrap_err(),
            SiteBookError::InsideItself
        );
        book.move_group(&path(&["Home", "Clients"]), &[]).unwrap();
        assert_eq!(book.groups_in(&[]), ["Office", "Home", "Clients"]);
    }

    #[test]
    fn deleting_a_group_deletes_everything_inside() {
        let mut book = book();
        let removed = book.remove_group(&path(&["Work"])).unwrap();
        let mut names: Vec<&str> = removed.iter().map(|site| site.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["beta", "delta", "gamma"]);
        assert_eq!(book.groups_in(&[]), ["Home"]);
        assert_eq!(book.sites.len(), 1);
        assert_eq!(
            book.remove_group(&path(&["Work"])).unwrap_err(),
            SiteBookError::NoSuchGroup
        );
        assert_eq!(
            book.remove_group(&[]).unwrap_err(),
            SiteBookError::NoSuchGroup,
            "the top level cannot be deleted"
        );
    }

    #[test]
    fn options_inherit_from_global_through_groups_to_the_site() {
        let mut book = book();
        let global = SiteOptions::default();
        let gamma = book
            .site_named(&path(&["Work", "Clients"]), "gamma")
            .unwrap()
            .id
            .clone();
        assert_eq!(
            book.options_for(&global, book.site(&gamma).unwrap()),
            global
        );

        book.set_group_options(
            &path(&["Work"]),
            SiteOverrides {
                data_mode: Some(DataMode::Active),
                retry_count: Some(9),
                ..SiteOverrides::default()
            },
        )
        .unwrap();
        book.set_group_options(
            &path(&["Work", "Clients"]),
            SiteOverrides {
                retry_count: Some(2),
                list_command: Some(ListCommand::StatL),
                ..SiteOverrides::default()
            },
        )
        .unwrap();
        book.site_mut(&gamma).unwrap().options.list_command = Some(ListCommand::Mlsd);

        let options = book.options_for(&global, book.site(&gamma).unwrap());
        assert_eq!(options.data_mode, DataMode::Active, "from the outer group");
        assert_eq!(
            options.retry_count, 2,
            "the inner group wins over the outer"
        );
        assert_eq!(
            options.list_command,
            ListCommand::Mlsd,
            "the site wins over both"
        );
        assert_eq!(
            options.retry_delay_seconds, global.retry_delay_seconds,
            "untouched"
        );

        let delta = book
            .site_named(&path(&["Work", "Clients"]), "delta")
            .unwrap();
        assert_eq!(
            book.options_for(&global, delta).list_command,
            ListCommand::StatL
        );
        let beta = book.site_named(&path(&["Work"]), "beta").unwrap();
        assert_eq!(book.options_for(&global, beta).retry_count, 9);
        let alpha = book.site_named(&[], "alpha").unwrap();
        assert_eq!(
            book.options_for(&global, alpha),
            global,
            "outside the groups"
        );

        // Options follow a group when it is renamed.
        book.rename_group(&path(&["Work"]), "Office").unwrap();
        assert_eq!(
            book.options_for(&global, book.site(&gamma).unwrap())
                .data_mode,
            DataMode::Active
        );
        assert_eq!(
            book.set_group_options(&path(&["Gone"]), SiteOverrides::default())
                .unwrap_err(),
            SiteBookError::NoSuchGroup
        );
    }

    #[test]
    fn search() {
        let mut book = book();
        let gamma = book
            .site_named(&path(&["Work", "Clients"]), "gamma")
            .unwrap()
            .id
            .clone();
        book.site_mut(&gamma).unwrap().notes = "Ask Maria for the password".to_owned();
        let found = |text: &str| {
            book.search(text)
                .map(|site| site.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(found("ALPHA"), ["alpha"]);
        assert_eq!(found("maria"), ["gamma"]);
        assert_eq!(found("clients"), ["gamma", "delta"], "group names count");
        assert_eq!(found("example.org").len(), 4, "addresses count");
        assert_eq!(found("").len(), 4);
        assert!(found("zzz").is_empty());
    }

    #[test]
    fn the_file_round_trips_and_holds_no_password_field() {
        let mut book = book();
        let gamma = book
            .site_named(&path(&["Work", "Clients"]), "gamma")
            .unwrap()
            .id
            .clone();
        {
            let site = book.site_mut(&gamma).unwrap();
            site.connection = ConnectionType::Sftp;
            site.proxy = ProxyChoice::Named("office".to_owned());
            site.time_zone = TimeZone::OffsetMinutes(-330);
            site.login_commands = path(&["SITE IDLE 7200", "SITE WHO"]);
            site.trusted_certificates = path(&["aa:bb"]);
            site.bookmarks.push(Bookmark {
                caption: "Incoming".to_owned(),
                remote_path: "/incoming".to_owned(),
                local_path: "/home/me/in".to_owned(),
                synchronized: BookmarkSync::Enabled,
            });
            site.options.keep_alive = Some(true);
        }
        book.set_group_options(
            &path(&["Work"]),
            SiteOverrides {
                retry_count: Some(9),
                ..SiteOverrides::default()
            },
        )
        .unwrap();
        book.remember_quick_connect(site("quick", &[]), 10);

        let text = book.to_toml().unwrap();
        assert_eq!(SiteBook::from_toml(&text).unwrap(), book);
        assert!(!text.to_lowercase().contains("password"), "{text}");
        assert!(
            text.contains("proxy = { named = \"office\" }") || text.contains("[sites.proxy]"),
            "{text}"
        );
        assert!(SiteEntry::KEYS.iter().all(|key| !key.contains("pass")));
    }

    #[test]
    fn an_empty_or_minimal_file_is_readable() {
        assert_eq!(SiteBook::from_toml("").unwrap(), SiteBook::default());
        let book = SiteBook::from_toml("[[sites]]\nname = \"x\"\naddresses = [\"h\"]\n").unwrap();
        let site = book.sites.first().unwrap();
        assert_eq!(site.id.len(), 32, "a hand-written site gets an identifier");
        assert_eq!(
            site.connection,
            ConnectionType::FtpExplicitTls,
            "encrypted unless told otherwise"
        );
        assert_eq!(site.endpoints(), [("h".to_owned(), 21)]);
    }

    #[test]
    fn a_hand_edited_file_is_repaired() {
        let text = r#"
            [[groups]]
            path = ["A"]
            [[groups]]
            path = ["A"]
            [[groups]]
            path = []
            [[groups]]
            path = ["B", ""]
            [[sites]]
            id = "same"
            name = "one"
            [[sites]]
            id = "same"
            name = "two"
            start_at = 5
            addresses = ["h"]
            group = ["A", ""]
        "#;
        let book = SiteBook::from_toml(text).unwrap();
        assert_eq!(book.groups.len(), 1);
        let (one, two) = (book.sites.first().unwrap(), book.sites.get(1).unwrap());
        assert_eq!(one.id, "same");
        assert_ne!(two.id, "same");
        assert_eq!(two.start_at, 0);
        assert_eq!(two.group, path(&["A"]));
    }

    #[test]
    fn quick_connect_history() {
        let mut book = SiteBook::new();
        let (first, dropped) = book.remember_quick_connect(site("a", &[]), 3);
        assert!(dropped.is_empty());
        book.remember_quick_connect(site("b", &[]), 3);
        book.remember_quick_connect(site("c", &[]), 3);
        // Connecting to the first again moves it to the top and keeps its identifier.
        let (again, dropped) = book.remember_quick_connect(site("a", &[]), 3);
        assert_eq!(again, first);
        assert!(dropped.is_empty());
        let names = |book: &SiteBook| {
            book.quick_connect
                .iter()
                .map(|entry| entry.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&book), ["a", "c", "b"]);
        // The oldest falls off, and is handed back so its secrets can go.
        let (_, dropped) = book.remember_quick_connect(site("d", &[]), 3);
        assert_eq!(names(&book), ["d", "a", "c"]);
        assert_eq!(
            dropped
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        // Another user on the same host is another entry.
        let mut other = site("a", &[]);
        other.user = "someone".to_owned();
        let (other_id, _) = book.remember_quick_connect(other, 10);
        assert_ne!(other_id, first);
        assert_eq!(book.quick_connect.len(), 4);
    }

    #[test]
    fn copying_a_quick_connect_entry_to_the_site_manager() {
        let mut book = book();
        let (id, _) = book.remember_quick_connect(site("alpha", &[]), 10);
        let promoted = book.promote_quick_connect(&id, &[]).unwrap();
        assert_eq!(
            promoted, id,
            "the identifier, and so the stored password, is kept"
        );
        assert_eq!(
            book.site(&id).unwrap().name,
            "alpha (2)",
            "the name was taken"
        );
        assert!(book.quick_connect.is_empty());
        assert_eq!(
            book.promote_quick_connect(&id, &[]).unwrap_err(),
            SiteBookError::NoSuchSite
        );
    }
}
