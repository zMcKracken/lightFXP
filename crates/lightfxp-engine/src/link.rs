// SPDX-License-Identifier: GPL-3.0-or-later

//! A connection to a site, whatever it speaks.
//!
//! The queue, the panes and the transfer rules do not care whether a site
//! is reached over FTP or SFTP: they list, fetch, send, rename and delete.
//! A [`Link`] gives them those verbs and keeps the differences to itself.
//! What only FTP can do, a transfer straight from one server to another,
//! goes through [`Link::ftp`].

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lightfxp_config::SiteOptions;
use lightfxp_config::choices::KeepAliveCommand;
use lightfxp_ftp::{FtpError, Observer, Session, TransferType};
use lightfxp_proto::xdupe::dupe_names_in_text;
use lightfxp_proto::{Entry, EntryKind, ListingTime, Precision};
use lightfxp_sftp::{SftpError, SftpSession};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::decide::Facts;
use crate::queue::Name;

/// What a link is made of.
pub enum Remote {
    /// An FTP session, encrypted or not.
    Ftp(Box<Session>),
    /// An SFTP session, and where to say what is done over it: unlike FTP
    /// there is no dialogue of commands and replies to show by itself.
    Sftp {
        /// The session.
        session: Box<SftpSession>,
        /// The log of the pane.
        observer: Arc<dyn Observer>,
    },
}

/// Why something asked of a site did not happen.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// From an FTP site.
    #[error(transparent)]
    Ftp(#[from] FtpError),
    /// From an SFTP site.
    #[error(transparent)]
    Sftp(#[from] SftpError),
}

impl LinkError {
    /// Whether this is the site's considered answer, as opposed to
    /// something that went wrong on the way.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        matches!(
            self,
            Self::Ftp(FtpError::Rejected { .. }) | Self::Sftp(SftpError::Refused(_))
        )
    }

    /// Whether the connection is of no use after this.
    #[must_use]
    pub const fn breaks_connection(&self) -> bool {
        match self {
            // 421 is the server saying goodbye.
            Self::Ftp(error) => matches!(
                error,
                FtpError::Io(_)
                    | FtpError::Closed
                    | FtpError::Timeout { .. }
                    | FtpError::InvalidReply(_)
                    | FtpError::Rejected { code: 421, .. }
            ),
            Self::Sftp(error) => error.breaks_connection(),
        }
    }

    /// Whether the same thing asked again could end differently. A refusal
    /// is final, except FTP's "not now" replies below 500.
    #[must_use]
    pub const fn worth_retrying(&self) -> bool {
        match self {
            Self::Ftp(error) => !matches!(error, FtpError::Rejected { code, .. } if *code >= 500),
            Self::Sftp(error) => !matches!(
                error,
                SftpError::Refused(_)
                    | SftpError::Authentication(_)
                    | SftpError::Key(_)
                    | SftpError::UnknownHostKey { .. }
                    | SftpError::ChangedHostKey { .. }
            ),
        }
    }

    /// The files a refusal says the site already has (glftpd's X-DUPE).
    #[must_use]
    pub fn dupes(&self) -> Vec<String> {
        match self {
            Self::Ftp(FtpError::Rejected { text, .. }) => dupe_names_in_text(text),
            _ => Vec::new(),
        }
    }
}

/// A connection to a site, and what the runner needs to know about the site.
pub struct Link {
    /// What identifies the site in queue items.
    pub key: String,
    /// What to call it.
    pub name: String,
    /// The connection.
    pub remote: Remote,
    /// The site's options.
    pub options: SiteOptions,
    /// How far east of UTC the site's clock is, in minutes.
    pub zone_minutes: i32,
    /// Directory listings fetched while working through the queue, so that
    /// a folder is listed once and not for every file in it.
    cache: HashMap<Vec<u8>, Vec<Entry>>,
    /// FlashFXP "Cache directories": the folders shown in a pane, as they
    /// were when last listed, so that going back to one does not ask the
    /// site again.
    visited: HashMap<Vec<u8>, (Instant, Vec<Entry>)>,
    /// A transfer was started on this connection and not seen through: the
    /// connection has to be settled, or replaced, before it is used again.
    pub unsettled: bool,
    /// The connection failed in a way that makes it unusable.
    pub broken: bool,
    /// Files go as they are: the site refused a text transfer, or speaks a
    /// protocol that has no such thing.
    pub binary_only: bool,
}

pub(crate) fn today() -> (u16, u8, u8) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    ListingTime::from_unix_seconds(now).map_or((1970, 1, 1), |time| {
        (time.year.unwrap_or(1970), time.month, time.day)
    })
}

fn facts_of_entry(entry: &Entry, zone_minutes: i32) -> Facts {
    Facts {
        size: entry.size,
        modified: entry
            .modified
            .and_then(|time| time.to_unix_seconds(today(), zone_minutes)),
    }
}

/// The folder a path is in.
fn parent(path: &[u8]) -> &[u8] {
    let trimmed = path.strip_suffix(b"/").unwrap_or(path);
    match trimmed.iter().rposition(|byte| *byte == b'/') {
        Some(0) | None => b"/",
        Some(slash) => trimmed.get(..slash).unwrap_or(b"/"),
    }
}

pub(crate) fn joined(folder: &[u8], name: &[u8]) -> Vec<u8> {
    let mut path = folder.to_vec();
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(name);
    path
}

fn shown(path: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(path)
}

/// FlashFXP "Expire after N Minutes": whether a listing of that age may
/// still be shown. Zero minutes never expires.
fn still_good(age: Duration, expiry_minutes: u32) -> bool {
    expiry_minutes == 0 || age < Duration::from_secs(u64::from(expiry_minutes) * 60)
}

/// Drops listings until what is left fits in `budget` bytes: those too
/// large to fit at all, then the oldest.
fn keep_within(visited: &mut HashMap<Vec<u8>, (Instant, Vec<Entry>)>, budget: usize) {
    // One that would not fit even alone goes first, rather than pushing
    // out everything else on its way.
    visited.retain(|_, (_, kept)| weight(kept) <= budget);
    while visited
        .values()
        .map(|(_, kept)| weight(kept))
        .sum::<usize>()
        > budget
    {
        let oldest = visited
            .iter()
            .min_by_key(|(_, (when, _))| *when)
            .map(|(path, _)| path.clone());
        match oldest {
            Some(path) => visited.remove(&path),
            None => break,
        };
    }
}

/// Roughly how many bytes a listing takes to keep.
fn weight(entries: &[Entry]) -> usize {
    entries
        .iter()
        .map(|entry| entry.name.len() + std::mem::size_of::<Entry>())
        .sum()
}

impl Link {
    /// Wraps a logged-in session.
    #[must_use]
    pub fn new(key: String, name: String, remote: Remote, options: SiteOptions) -> Self {
        // SFTP has no text mode: what is on one side is what arrives.
        let binary_only = matches!(remote, Remote::Sftp { .. });
        Self {
            key,
            name,
            remote,
            options,
            zone_minutes: 0,
            cache: HashMap::new(),
            visited: HashMap::new(),
            unsettled: false,
            broken: false,
            binary_only,
        }
    }

    /// The FTP session, if this is one: for what only FTP does.
    pub fn ftp(&mut self) -> Option<&mut Session> {
        match &mut self.remote {
            Remote::Ftp(session) => Some(session),
            Remote::Sftp { .. } => None,
        }
    }

    /// Whether this is an FTP connection.
    #[must_use]
    pub const fn is_ftp(&self) -> bool {
        matches!(self.remote, Remote::Ftp(_))
    }

    /// Forgets the listings kept while working: the next run looks afresh.
    pub fn forget_listings(&mut self) {
        self.cache.clear();
    }

    /// Forgets the listing of one folder.
    pub fn forget(&mut self, directory: &[u8]) {
        self.cache.remove(directory);
    }

    /// Remembers that a folder just made is empty.
    pub fn remember_empty(&mut self, directory: &[u8]) {
        self.cache.insert(directory.to_vec(), Vec::new());
    }

    /// The listing of a folder as it was when last shown, if the site's
    /// options say to keep such listings and this one is not too old.
    #[must_use]
    pub fn visited(&self, directory: &[u8]) -> Option<Vec<Entry>> {
        if !self.options.cache_directories {
            return None;
        }
        let (when, entries) = self.visited.get(directory)?;
        still_good(when.elapsed(), self.options.cache_expiry_minutes).then(|| entries.clone())
    }

    /// Keeps the listing of a folder just shown. `budget` is how many bytes
    /// of listings may be kept for this site: the oldest go first, and a
    /// listing larger than the budget is not kept at all.
    pub fn remember_visit(&mut self, directory: &[u8], entries: &[Entry], budget: usize) {
        if !self.options.cache_directories {
            return;
        }
        self.visited
            .insert(directory.to_vec(), (Instant::now(), entries.to_vec()));
        keep_within(&mut self.visited, budget);
    }

    /// Forgets how a folder looked: something in it changed.
    pub fn forget_visit(&mut self, directory: &[u8]) {
        self.visited.remove(directory);
    }

    /// A file arrived in a folder of this site: how the folder looked
    /// before is not how it looks now.
    pub fn arrived(&mut self, path: &[u8]) {
        self.forget_visit(parent(path));
    }

    /// Notes what an error means for the connection, and passes it on.
    fn learn(&mut self, error: LinkError) -> LinkError {
        if error.breaks_connection() {
            self.broken = true;
        }
        error
    }

    fn said(&self, what: &str) {
        if let Remote::Sftp { observer, .. } = &self.remote {
            observer.command(what);
        }
    }

    /// The entries of a folder given by its full path, asked of the site now.
    pub async fn list(&mut self, path: &[u8]) -> Result<Vec<Entry>, LinkError> {
        self.said(&format!("opendir {}", shown(path)));
        let listed = match &mut self.remote {
            Remote::Ftp(session) => session
                .list(Some(path))
                .await
                .map(|listing| listing.entries)
                .map_err(LinkError::from),
            Remote::Sftp { session, .. } => session.list(path).await.map_err(LinkError::from),
        };
        listed.map_err(|error| self.learn(error))
    }

    /// The entries of the folder a pane shows. An FTP session is in that
    /// folder already and lists where it is, which is what servers that
    /// dislike paths in `LIST` expect.
    pub async fn list_shown(&mut self, path: &[u8]) -> Result<Vec<Entry>, LinkError> {
        if matches!(self.remote, Remote::Sftp { .. }) {
            return self.list(path).await;
        }
        let listed = match &mut self.remote {
            Remote::Ftp(session) => session
                .list(None)
                .await
                .map(|listing| listing.entries)
                .map_err(LinkError::from),
            Remote::Sftp { .. } => Ok(Vec::new()),
        };
        listed.map_err(|error| self.learn(error))
    }

    /// The entries of a folder, from memory when it was listed before.
    pub async fn listing(&mut self, path: &[u8]) -> Result<&[Entry], LinkError> {
        if !self.cache.contains_key(path) {
            let entries = self.list(path).await?;
            self.cache.insert(path.to_vec(), entries);
        }
        Ok(self.cache.get(path).map_or(&[], Vec::as_slice))
    }

    /// Goes from the folder a pane shows into `target` (`..` for the one
    /// above) and returns where that is.
    pub async fn enter(&mut self, current: &[u8], target: &[u8]) -> Result<Vec<u8>, LinkError> {
        let entered = match &mut self.remote {
            Remote::Ftp(session) => {
                let moved = if target == b".." {
                    session.cdup().await
                } else {
                    session.cwd(target).await
                };
                match moved {
                    Ok(()) => session.pwd().await.map_err(LinkError::from),
                    Err(error) => Err(error.into()),
                }
            }
            Remote::Sftp { session, observer } => {
                let wanted = if target == b".." {
                    parent(current).to_vec()
                } else if target.starts_with(b"/") {
                    target.to_vec()
                } else {
                    joined(current, target)
                };
                observer.command(&format!("realpath {}", shown(&wanted)));
                enter_sftp(session, &wanted).await.map_err(LinkError::from)
            }
        };
        entered.map_err(|error| self.learn(error))
    }

    /// Puts a session that was just opened again where the pane was.
    pub async fn return_to(&mut self, path: &[u8]) {
        if let Remote::Ftp(session) = &mut self.remote {
            let _ = session.cwd(path).await;
        }
    }

    /// What the site says about a file: from the listing of its folder, or,
    /// with "Request size/date prior to transfer", asked just now.
    pub async fn facts(&mut self, path: &Name, fresh: bool) -> Result<Option<Facts>, LinkError> {
        let zone = self.zone_minutes;
        if fresh {
            let asked = match &mut self.remote {
                Remote::Ftp(session) if session.features().size() => {
                    match session.size(path.as_bytes()).await {
                        Ok(size) => {
                            let modified = session
                                .modification_time(path.as_bytes())
                                .await
                                .ok()
                                .and_then(|time| time.to_unix_seconds(today(), zone));
                            Some(Ok(Some(Facts {
                                size: Some(size),
                                modified,
                            })))
                        }
                        // Refused: there is no such file.
                        Err(FtpError::Rejected { .. }) => Some(Ok(None)),
                        Err(error) => Some(Err(LinkError::from(error))),
                    }
                }
                Remote::Ftp(_) => None,
                Remote::Sftp { session, .. } => Some(
                    session
                        .stat(path.as_bytes())
                        .await
                        .map(|found| found.map(|entry| facts_of_entry(&entry, 0)))
                        .map_err(LinkError::from),
                ),
            };
            if let Some(answer) = asked {
                return answer.map_err(|error| self.learn(error));
            }
        }
        let name = path.file_name().to_vec();
        let folder = parent(path.as_bytes()).to_vec();
        match self.listing(&folder).await {
            Ok(entries) => Ok(entries
                .iter()
                .find(|entry| entry.name == name)
                .map(|entry| facts_of_entry(entry, zone))),
            // A folder that cannot be listed holds no such file as far as we know.
            Err(error) if error.is_refusal() => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The date of a file to the second, where the site can be asked for
    /// it apart from its listings.
    pub async fn exact_date(&mut self, path: &[u8]) -> Option<(i64, Precision)> {
        let zone = self.zone_minutes;
        match &mut self.remote {
            Remote::Ftp(session) if session.features().mdtm() => session
                .modification_time(path)
                .await
                .ok()
                .and_then(|time| time.to_unix_seconds(today(), zone)),
            Remote::Ftp(_) => None,
            Remote::Sftp { session, .. } => session
                .stat(path)
                .await
                .ok()
                .flatten()
                .and_then(|entry| entry.modified)
                .and_then(|time| time.to_unix_seconds(today(), 0)),
        }
    }

    /// Whether a transfer can start in the middle of a file, as far as the
    /// site says. One that was not asked, or did not say, is given the
    /// benefit of the doubt.
    #[must_use]
    pub fn can_restart(&self) -> bool {
        match &self.remote {
            Remote::Ftp(session) => {
                let features = session.features();
                features.is_empty() || features.rest_stream()
            }
            Remote::Sftp { .. } => true,
        }
    }

    /// The site's address, when known.
    #[must_use]
    pub fn peer_ip(&self) -> Option<IpAddr> {
        match &self.remote {
            Remote::Ftp(session) => Some(session.peer().ip()),
            Remote::Sftp { session, .. } => session.peer(),
        }
    }

    /// Whether FTP's `MODE Z` is in use on this connection.
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        match &self.remote {
            Remote::Ftp(session) => session.is_compressed(),
            Remote::Sftp { .. } => false,
        }
    }

    /// Stops using `MODE Z` on this connection.
    pub fn give_up_compression(&mut self) {
        if let Remote::Ftp(session) = &mut self.remote {
            session.give_up_compression();
        }
    }

    /// Fetches a file into `sink`, from `offset` on. Returns the bytes received.
    pub async fn download(
        &mut self,
        path: &[u8],
        offset: u64,
        sink: &mut (impl AsyncWrite + Unpin + Send),
        text: bool,
    ) -> Result<u64, LinkError> {
        if offset > 0 {
            self.said(&format!("open {} (read from {offset})", shown(path)));
        } else {
            self.said(&format!("open {} (read)", shown(path)));
        }
        self.unsettled = true;
        let received = match &mut self.remote {
            Remote::Ftp(session) => {
                session.set_file_type(if text {
                    TransferType::Ascii
                } else {
                    TransferType::Binary
                });
                session
                    .retrieve(path, offset, sink)
                    .await
                    .map_err(LinkError::from)
            }
            Remote::Sftp { session, .. } => session
                .retrieve(path, offset, sink)
                .await
                .map_err(LinkError::from),
        };
        self.unsettled = false;
        received.map_err(|error| self.learn(error))
    }

    /// Sends `source` to a file, from `offset` on. Returns the bytes sent.
    pub async fn upload(
        &mut self,
        path: &[u8],
        offset: u64,
        source: &mut (impl AsyncRead + Unpin + Send),
        text: bool,
    ) -> Result<u64, LinkError> {
        if offset > 0 {
            self.said(&format!("open {} (write from {offset})", shown(path)));
        } else {
            self.said(&format!("open {} (write)", shown(path)));
        }
        self.unsettled = true;
        let sent = match &mut self.remote {
            Remote::Ftp(session) => {
                session.set_file_type(if text {
                    TransferType::Ascii
                } else {
                    TransferType::Binary
                });
                session
                    .store(path, offset, source)
                    .await
                    .map_err(LinkError::from)
            }
            Remote::Sftp { session, .. } => session
                .store(path, offset, source)
                .await
                .map_err(LinkError::from),
        };
        self.unsettled = false;
        self.forget(parent(path));
        sent.map_err(|error| self.learn(error))
    }

    /// Makes a folder.
    pub async fn mkdir(&mut self, path: &[u8]) -> Result<(), LinkError> {
        self.said(&format!("mkdir {}", shown(path)));
        let made = match &mut self.remote {
            Remote::Ftp(session) => session.mkdir(path).await.map_err(LinkError::from),
            Remote::Sftp { session, .. } => session.mkdir(path).await.map_err(LinkError::from),
        };
        self.forget_visit(parent(path));
        made.map_err(|error| self.learn(error))
    }

    /// Removes an empty folder.
    pub async fn rmdir(&mut self, path: &[u8]) -> Result<(), LinkError> {
        self.said(&format!("rmdir {}", shown(path)));
        let removed = match &mut self.remote {
            Remote::Ftp(session) => session.rmdir(path).await.map_err(LinkError::from),
            Remote::Sftp { session, .. } => session.rmdir(path).await.map_err(LinkError::from),
        };
        self.forget_visit(path);
        self.forget_visit(parent(path));
        removed.map_err(|error| self.learn(error))
    }

    /// Deletes a file.
    pub async fn delete(&mut self, path: &[u8]) -> Result<(), LinkError> {
        self.said(&format!("remove {}", shown(path)));
        let removed = match &mut self.remote {
            Remote::Ftp(session) => session.delete(path).await.map_err(LinkError::from),
            Remote::Sftp { session, .. } => session.delete(path).await.map_err(LinkError::from),
        };
        self.forget_visit(path);
        self.forget_visit(parent(path));
        removed.map_err(|error| self.learn(error))
    }

    /// Renames or moves something.
    pub async fn rename(&mut self, from: &[u8], to: &[u8]) -> Result<(), LinkError> {
        self.said(&format!("rename {} {}", shown(from), shown(to)));
        let renamed = match &mut self.remote {
            Remote::Ftp(session) => session.rename(from, to).await.map_err(LinkError::from),
            Remote::Sftp { session, .. } => session.rename(from, to).await.map_err(LinkError::from),
        };
        // What was under the old name is under the new one now: nothing
        // remembered about either place holds.
        self.visited.retain(|kept, _| !kept.starts_with(from));
        self.forget_visit(parent(from));
        self.forget_visit(parent(to));
        renamed.map_err(|error| self.learn(error))
    }

    /// Gives a file a date, in seconds since 1970 UTC. `Ok(false)` where
    /// the site has no way of doing it.
    pub async fn set_date(&mut self, path: &[u8], seconds: u64) -> Result<bool, LinkError> {
        let set = match &mut self.remote {
            Remote::Ftp(session) => {
                if !session.features().mfmt() {
                    return Ok(false);
                }
                let Some(time) = ListingTime::from_unix_seconds(seconds) else {
                    return Ok(false);
                };
                let clock = time.time;
                let stamp = format!(
                    "{:04}{:02}{:02}{:02}{:02}{:02}",
                    time.year.unwrap_or(1970),
                    time.month,
                    time.day,
                    clock.map_or(0, |clock| clock.hour),
                    clock.map_or(0, |clock| clock.minute),
                    clock.and_then(|clock| clock.second).unwrap_or(0)
                );
                session
                    .set_modification_time(path, &stamp)
                    .await
                    .map_err(LinkError::from)
            }
            Remote::Sftp { session, observer } => {
                // SFTP's dates stop in 2106; a date beyond is not one of a file.
                let Ok(seconds) = u32::try_from(seconds) else {
                    return Ok(false);
                };
                observer.command(&format!("setstat {} mtime={seconds}", shown(path)));
                session
                    .set_modified(path, seconds)
                    .await
                    .map_err(LinkError::from)
            }
        };
        match set {
            Ok(()) => Ok(true),
            Err(error) => Err(self.learn(error)),
        }
    }

    /// Sends a command typed by hand: an FTP command, or over SFTP a
    /// command for the site's shell. `Ok(Some(..))` is the site's "no".
    pub async fn command(&mut self, line: &str) -> Result<Option<String>, LinkError> {
        let answered = match &mut self.remote {
            Remote::Ftp(session) => session
                .raw(line)
                .await
                .map(|reply| {
                    reply
                        .is_negative()
                        .then(|| format!("{line}: {} {}", reply.code(), reply.text_lossy()))
                })
                .map_err(LinkError::from),
            Remote::Sftp { session, observer } => {
                observer.command(&format!("exec {line}"));
                match session.execute(line).await {
                    Ok((output, status)) => {
                        for printed in output.lines() {
                            observer.note(printed);
                        }
                        Ok(match status {
                            Some(0) => None,
                            Some(code) => Some(format!("{line}: exit status {code}")),
                            None => Some(format!("{line}: the site did not run it")),
                        })
                    }
                    Err(error) => Err(error.into()),
                }
            }
        };
        answered.map_err(|error| self.learn(error))
    }

    /// Brings back to order a connection left in the middle of a transfer,
    /// of a listing or of a command. One that cannot be is marked as broken.
    pub async fn settle(&mut self) {
        // In the middle of a transfer, or of anything else: a command
        // sent and never heard answered leaves its reply for the next one.
        let out_of_step = matches!(&self.remote, Remote::Ftp(session) if session.is_out_of_step());
        if !self.unsettled && !out_of_step {
            return;
        }
        self.unsettled = false;
        self.forget_listings();
        match &mut self.remote {
            Remote::Ftp(session) => {
                let settled = tokio::time::timeout(Duration::from_secs(8), session.abort()).await;
                if !matches!(settled, Ok(Ok(()))) {
                    self.broken = true;
                }
            }
            // An SFTP transfer that is dropped closes its file: nothing is
            // left half done on the connection.
            Remote::Sftp { session, .. } => {
                if session.is_closed() {
                    self.broken = true;
                }
            }
        }
    }

    /// FlashFXP "Keep Alives": something harmless said to a connection that
    /// sits idle. Returns the listing when the command chosen fetches one
    /// to show.
    pub async fn keep_alive(
        &mut self,
        command: KeepAliveCommand,
        path: &[u8],
    ) -> Result<Option<Vec<Entry>>, LinkError> {
        let wants_listing = matches!(command, KeepAliveCommand::List | KeepAliveCommand::Refresh);
        if wants_listing {
            let entries = self.list_shown(path).await?;
            return Ok((command == KeepAliveCommand::Refresh).then_some(entries));
        }
        let sent = match &mut self.remote {
            Remote::Ftp(session) => match command {
                KeepAliveCommand::Pwd => session.pwd().await.map(drop),
                KeepAliveCommand::Cwd => session.cwd(path).await,
                _ => session.noop().await,
            }
            .map_err(LinkError::from),
            // SSH has a keep-alive of its own, whatever FTP command was chosen.
            Remote::Sftp { session, .. } => session.keep_alive().await.map_err(LinkError::from),
        };
        match sent {
            Ok(()) => Ok(None),
            Err(error) => Err(self.learn(error)),
        }
    }

    /// Says goodbye and closes the connection.
    pub async fn quit(self) {
        let goodbye = async {
            match self.remote {
                Remote::Ftp(session) => drop(session.quit().await),
                Remote::Sftp { session, .. } => drop(session.quit().await),
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(5), goodbye).await;
    }
}

/// The real path of a folder on an SFTP site, having checked that it is one.
pub(crate) async fn enter_sftp(session: &SftpSession, wanted: &[u8]) -> Result<Vec<u8>, SftpError> {
    let real = session.real_path(wanted).await?;
    match session.stat(&real).await? {
        Some(entry) if entry.kind == EntryKind::Directory => Ok(real),
        Some(_) => Err(SftpError::Refused(format!(
            "{} is not a directory",
            shown(&real)
        ))),
        None => Err(SftpError::Refused(format!(
            "{}: no such directory",
            shown(wanted)
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remembered_listing_expires_after_the_minutes_of_the_site_or_never() {
        let minutes = |count: u64| Duration::from_secs(count * 60);
        assert!(still_good(minutes(29), 30));
        assert!(!still_good(minutes(30), 30));
        assert!(!still_good(minutes(600), 30));
        assert!(still_good(Duration::from_secs(59), 1));
        // Zero is "never expires".
        assert!(still_good(minutes(100_000), 0));
    }

    #[test]
    fn remembered_listings_stay_within_their_budget_and_the_oldest_go_first() {
        let listing = |files: usize| -> Vec<Entry> {
            (0..files)
                .map(|index| Entry::new(format!("file-{index:04}").into_bytes(), EntryKind::File))
                .collect()
        };
        let one = weight(&listing(10));
        let start = Instant::now();
        let mut visited = HashMap::new();
        for (age, path) in [(3, "/old"), (2, "/middle"), (1, "/new")] {
            // The larger the offset, the later it was listed.
            let when = start + Duration::from_secs(10 - age);
            visited.insert(path.as_bytes().to_vec(), (when, listing(10)));
        }
        // Room for all three: nothing goes.
        keep_within(&mut visited, one * 3);
        assert_eq!(visited.len(), 3);
        // Room for two: the oldest goes.
        keep_within(&mut visited, one * 2);
        assert!(!visited.contains_key(b"/old".as_slice()));
        assert_eq!(visited.len(), 2);
        // Something larger than the whole budget is not kept, and takes
        // nothing else with it.
        visited.insert(
            b"/huge".to_vec(),
            (start + Duration::from_secs(60), listing(100)),
        );
        keep_within(&mut visited, one * 2);
        assert!(!visited.contains_key(b"/huge".as_slice()));
        assert_eq!(visited.len(), 2);
        // No budget at all: nothing is remembered.
        keep_within(&mut visited, 0);
        assert!(visited.is_empty());
        // An empty listing weighs nothing and is always worth keeping.
        visited.insert(b"/empty".to_vec(), (start, Vec::new()));
        keep_within(&mut visited, 0);
        assert_eq!(visited.len(), 1);
    }

    #[test]
    fn the_folder_a_path_is_in() {
        assert_eq!(parent(b"/a/b/c.bin"), b"/a/b");
        assert_eq!(parent(b"/a/b/"), b"/a");
        assert_eq!(parent(b"/a"), b"/");
        assert_eq!(parent(b"/"), b"/");
        assert_eq!(parent(b"name"), b"/");
        assert_eq!(joined(b"/a", b"b"), b"/a/b");
        assert_eq!(joined(b"/", b"b"), b"/b");
        assert_eq!(joined(b"/a/", b"b"), b"/a/b");
    }

    #[test]
    fn what_an_error_means() {
        let reply = |lines: &[&[u8]]| {
            let mut parser = lightfxp_proto::ReplyParser::new();
            let mut parsed = None;
            for line in lines {
                parsed = parser.push_line(line).unwrap();
            }
            FtpError::rejected("STOR x", &parsed.unwrap())
        };
        let refused_for_good = LinkError::from(reply(&[b"553 Permission denied"]));
        assert!(refused_for_good.is_refusal());
        assert!(!refused_for_good.worth_retrying());
        assert!(!refused_for_good.breaks_connection());

        let not_now = LinkError::from(reply(&[b"450 Try later"]));
        assert!(not_now.is_refusal() && not_now.worth_retrying());

        let gone = LinkError::from(FtpError::Closed);
        assert!(!gone.is_refusal() && gone.worth_retrying() && gone.breaks_connection());

        let sftp_no = LinkError::from(SftpError::Refused(
            "cannot write /x: Permission denied".to_owned(),
        ));
        assert!(sftp_no.is_refusal());
        assert!(!sftp_no.worth_retrying() && !sftp_no.breaks_connection());

        let sftp_gone = LinkError::from(SftpError::Ssh("Disconnected".to_owned()));
        assert!(!sftp_gone.is_refusal());
        assert!(sftp_gone.worth_retrying() && sftp_gone.breaks_connection());

        // A file of this computer that cannot be written says nothing about the site.
        let local = LinkError::from(SftpError::Local(std::io::Error::other("disk full")));
        assert!(!local.breaks_connection() && !local.is_refusal());

        // Never by itself: these need a person.
        for needs_someone in [
            SftpError::Authentication("no".to_owned()),
            SftpError::Key("no".to_owned()),
            SftpError::UnknownHostKey {
                algorithm: "ssh-ed25519".to_owned(),
                fingerprint: "SHA256:x".to_owned(),
            },
            SftpError::ChangedHostKey {
                algorithm: "ssh-ed25519".to_owned(),
                fingerprint: "SHA256:x".to_owned(),
            },
        ] {
            assert!(!LinkError::from(needs_someone).worth_retrying());
        }

        // Only an FTP refusal names duplicates.
        let dupe = LinkError::from(reply(&[b"553- X-DUPE: a.rar", b"553 Dupe"]));
        assert_eq!(dupe.dupes(), ["a.rar"]);
        assert!(sftp_no.dupes().is_empty());
    }
}
