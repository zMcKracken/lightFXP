// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine as a service: requests in, events out.
//!
//! The interface never touches the network. It sends [`Request`]s and draws
//! whatever the [`Event`]s say; the command-line client could do the same.
//! Two panes exist, each showing either a local directory or a remote site.
//!
//! Requests are handled one at a time, like FlashFXP handles its queue. While
//! a transfer runs, other requests wait.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use lightfxp_ftp::{FtpError, Observer, Security, Session};
use lightfxp_net::{Fingerprint, RustlsSession, TlsError};
use lightfxp_proto::{Entry, EntryKind, ListingTime, Reply};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::fxp::{self, FxpOptions};
use crate::spec::{ConnectionSpec, Protection};

/// One of the two panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneId {
    /// The left pane.
    Left,
    /// The right pane.
    Right,
}

impl PaneId {
    /// The other pane.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

/// What the interface asks of the engine.
#[derive(Debug)]
pub enum Request {
    /// Connect a pane to a site.
    Connect {
        /// The pane to connect.
        pane: PaneId,
        /// Where and how to connect.
        spec: Box<ConnectionSpec>,
    },
    /// Show a local directory in a pane.
    OpenLocal {
        /// The pane.
        pane: PaneId,
        /// The directory.
        path: PathBuf,
    },
    /// Close whatever a pane shows.
    Disconnect {
        /// The pane.
        pane: PaneId,
    },
    /// Enter a directory: a name in the current one, `..`, or an absolute path.
    ChangeDirectory {
        /// The pane.
        pane: PaneId,
        /// The directory.
        path: Vec<u8>,
    },
    /// List the current directory again.
    Refresh {
        /// The pane.
        pane: PaneId,
    },
    /// Transfer entries of one pane's current directory to the other pane's.
    Transfer {
        /// The pane the entries are in.
        from: PaneId,
        /// Their names.
        names: Vec<Vec<u8>>,
    },
    /// Send a command as typed.
    Raw {
        /// The pane, which must show a site.
        pane: PaneId,
        /// The command line.
        line: String,
    },
}

/// How a pane's content is protected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneSecurity {
    /// A local directory.
    Local,
    /// A site reached without encryption.
    Clear,
    /// A site reached with encryption; the text names the protocol.
    Encrypted(String),
}

/// What kind of line a log entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    /// A command sent to a server.
    Command,
    /// A reply from a server.
    Reply,
    /// A note from the engine.
    Note,
    /// An error.
    Error,
}

/// The direction of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferKind {
    /// Site to local directory.
    Download,
    /// Local directory to site.
    Upload,
    /// Site to site, without passing through this computer.
    SiteToSite,
    /// Local directory to local directory.
    LocalCopy,
}

/// What the engine tells the interface.
#[derive(Debug, Clone)]
pub enum Event {
    /// A pane now shows something.
    PaneOpened {
        /// The pane.
        pane: PaneId,
        /// The site's host, or empty for a local directory.
        title: String,
        /// How it is protected.
        security: PaneSecurity,
    },
    /// A pane shows nothing any more.
    PaneClosed {
        /// The pane.
        pane: PaneId,
    },
    /// The contents of a pane's current directory.
    Listing {
        /// The pane.
        pane: PaneId,
        /// The directory.
        path: Vec<u8>,
        /// Its entries.
        entries: Vec<Entry>,
    },
    /// A line for the status log.
    Log {
        /// The pane it concerns, if any.
        pane: Option<PaneId>,
        /// What kind of line.
        kind: LogKind,
        /// The text.
        text: String,
    },
    /// A site presented a certificate that is not trusted. Connecting again
    /// with the fingerprint among the approved ones accepts it.
    CertificateRefused {
        /// The pane that was connecting.
        pane: PaneId,
        /// The connection that was being made.
        spec: Box<ConnectionSpec>,
        /// The host that presented the certificate.
        host: String,
        /// SHA-256 of the certificate.
        fingerprint: Fingerprint,
        /// Why it was refused.
        reason: String,
    },
    /// A transfer was added to the queue.
    TransferQueued {
        /// Identifies the transfer in later events.
        id: u64,
        /// File name.
        name: Vec<u8>,
        /// Direction.
        kind: TransferKind,
        /// Where it comes from, for display.
        source: String,
        /// Where it goes, for display.
        target: String,
        /// Size in bytes, when known.
        size: Option<u64>,
    },
    /// Bytes moved so far. Never sent for site-to-site transfers, whose data
    /// does not pass through this computer.
    TransferProgress {
        /// The transfer.
        id: u64,
        /// Bytes transferred.
        bytes: u64,
    },
    /// A transfer finished.
    TransferDone {
        /// The transfer.
        id: u64,
    },
    /// A transfer failed.
    TransferFailed {
        /// The transfer.
        id: u64,
        /// Why.
        reason: String,
    },
    /// A request could not be carried out.
    Failed {
        /// The pane it concerned, if any.
        pane: Option<PaneId>,
        /// What happened.
        message: String,
    },
}

/// A handle to a running engine.
#[derive(Debug)]
pub struct Engine {
    /// Where requests go.
    pub requests: UnboundedSender<Request>,
    /// Where events arrive.
    pub events: UnboundedReceiver<Event>,
}

/// Called after each event, so the interface can wake up and draw.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Starts the engine on the current Tokio runtime.
#[must_use]
pub fn start(wake: Wake) -> Engine {
    let (requests, incoming) = unbounded_channel();
    let (outgoing, events) = unbounded_channel();
    let service = Service {
        panes: [Pane::Empty, Pane::Empty],
        events: Events {
            sender: outgoing,
            wake,
        },
        next_id: 1,
        backlog: VecDeque::new(),
    };
    tokio::spawn(service.run(incoming));
    Engine { requests, events }
}

#[derive(Clone)]
struct Events {
    sender: UnboundedSender<Event>,
    wake: Wake,
}

impl Events {
    fn send(&self, event: Event) {
        // The interface going away is not an error worth reporting to anyone.
        let _ = self.sender.send(event);
        (self.wake)();
    }

    fn log(&self, pane: Option<PaneId>, kind: LogKind, text: impl Into<String>) {
        self.send(Event::Log {
            pane,
            kind,
            text: text.into(),
        });
    }
}

/// Forwards a session's dialogue to the event stream.
struct PaneObserver {
    pane: PaneId,
    events: Events,
}

impl Observer for PaneObserver {
    fn command(&self, text: &str) {
        self.events.log(Some(self.pane), LogKind::Command, text);
    }

    fn reply(&self, reply: &Reply) {
        for line in reply.text_lossy().lines() {
            self.events.log(
                Some(self.pane),
                LogKind::Reply,
                format!("{} {line}", reply.code()),
            );
        }
    }

    fn note(&self, text: &str) {
        self.events.log(Some(self.pane), LogKind::Note, text);
    }
}

/// Whether another attempt could end differently: the network failed or the
/// server sent us away for now (421), as opposed to refusing who we are or
/// what we asked.
fn worth_retrying(error: &FtpError) -> bool {
    match error {
        FtpError::Io(_) | FtpError::Timeout { .. } | FtpError::Closed => true,
        FtpError::Rejected { code, .. } => *code == 421,
        _ => false,
    }
}

enum Pane {
    Empty,
    Local {
        path: PathBuf,
        entries: Vec<Entry>,
    },
    Remote {
        session: Box<Session>,
        host: String,
        path: Vec<u8>,
        entries: Vec<Entry>,
    },
}

struct Service {
    panes: [Pane; 2],
    events: Events,
    next_id: u64,
    /// Requests that arrived while one was being carried out and wait their turn.
    backlog: VecDeque<Request>,
}

impl Service {
    async fn run(mut self, mut requests: UnboundedReceiver<Request>) {
        loop {
            // Requests set aside while a connection was being retried come first.
            let request = match self.backlog.pop_front() {
                Some(request) => request,
                None => match requests.recv().await {
                    Some(request) => request,
                    None => return,
                },
            };
            self.handle(request, &mut requests).await;
        }
    }

    fn pane(&mut self, pane: PaneId) -> &mut Pane {
        // `index()` is 0 or 1 and the array has two elements.
        #[expect(clippy::indexing_slicing, reason = "PaneId::index is always in range")]
        &mut self.panes[pane.index()]
    }

    fn fail(&self, pane: Option<PaneId>, message: impl Into<String>) {
        let message = message.into();
        self.events.log(pane, LogKind::Error, message.clone());
        self.events.send(Event::Failed { pane, message });
    }

    async fn handle(&mut self, request: Request, requests: &mut UnboundedReceiver<Request>) {
        match request {
            Request::Connect { pane, spec } => self.connect(pane, spec, requests).await,
            Request::OpenLocal { pane, path } => {
                *self.pane(pane) = Pane::Local {
                    path,
                    entries: Vec::new(),
                };
                self.events.send(Event::PaneOpened {
                    pane,
                    title: String::new(),
                    security: PaneSecurity::Local,
                });
                self.refresh(pane).await;
            }
            Request::Disconnect { pane } => {
                if let Pane::Remote { session, .. } =
                    std::mem::replace(self.pane(pane), Pane::Empty)
                {
                    let _ = session.quit().await;
                }
                self.events.send(Event::PaneClosed { pane });
            }
            Request::ChangeDirectory { pane, path } => self.change_directory(pane, &path).await,
            Request::Refresh { pane } => self.refresh(pane).await,
            Request::Transfer { from, names } => {
                for name in names {
                    self.transfer(from, &name).await;
                }
                self.refresh(from.other()).await;
            }
            Request::Raw { pane, line } => {
                let outcome = match self.pane(pane) {
                    Pane::Remote { session, .. } => session.raw(&line).await.map(drop),
                    _ => return self.fail(Some(pane), "This pane is not connected to a site."),
                };
                if let Err(error) = outcome {
                    self.fail(Some(pane), error.to_string());
                }
            }
        }
    }

    /// Connects a pane: every address in turn, and the whole list again
    /// after a pause for as many times as the site allows, until one answers
    /// and lets us in. An untrusted certificate or a refused login stops at
    /// once: trying again would not change the answer.
    async fn connect(
        &mut self,
        pane: PaneId,
        spec: Box<ConnectionSpec>,
        requests: &mut UnboundedReceiver<Request>,
    ) {
        if spec.endpoints.is_empty() {
            return self.fail(Some(pane), "The site has no address.");
        }
        let mut last_error = None;
        for round in 0..=spec.retries {
            if round > 0 {
                self.events.log(
                    Some(pane),
                    LogKind::Note,
                    format!(
                        "Trying again in {} s (attempt {} of {})",
                        spec.retry_delay.as_secs(),
                        round + 1,
                        spec.retries + 1
                    ),
                );
                if !self.pause(pane, spec.retry_delay, requests).await {
                    return self
                        .events
                        .log(Some(pane), LogKind::Note, "Stopped trying to connect");
                }
            }
            for (host, port) in &spec.endpoints {
                self.events.log(
                    Some(pane),
                    LogKind::Note,
                    format!("Connecting to {host}:{port}"),
                );
                let attempt = Self::open_session(self.events.clone(), pane, &spec, host, *port);
                match attempt.await {
                    Ok((session, path)) => {
                        let security = match session.control_tls() {
                            Some(info) => PaneSecurity::Encrypted(info.protocol.clone()),
                            None => PaneSecurity::Clear,
                        };
                        *self.pane(pane) = Pane::Remote {
                            session: Box::new(session),
                            host: spec.name.clone(),
                            path,
                            entries: Vec::new(),
                        };
                        self.events.send(Event::PaneOpened {
                            pane,
                            title: spec.name.clone(),
                            security,
                        });
                        return self.refresh(pane).await;
                    }
                    Err(FtpError::Tls(TlsError::UntrustedCertificate {
                        fingerprint,
                        reason,
                        ..
                    })) => {
                        self.events.log(
                            Some(pane),
                            LogKind::Error,
                            format!("The server's certificate is not trusted: {reason}"),
                        );
                        let host = host.clone();
                        return self.events.send(Event::CertificateRefused {
                            pane,
                            spec,
                            host,
                            fingerprint,
                            reason,
                        });
                    }
                    Err(error) if !worth_retrying(&error) => {
                        return self.fail(Some(pane), error.to_string());
                    }
                    Err(error) => {
                        self.events
                            .log(Some(pane), LogKind::Error, error.to_string());
                        last_error = Some(error);
                    }
                }
            }
        }
        let message = last_error.map_or_else(String::new, |error| error.to_string());
        self.fail(Some(pane), message);
    }

    /// Waits before the next attempt at connecting `pane`. Requests that
    /// arrive meanwhile are set aside for later, except one that makes the
    /// attempt pointless (disconnecting that pane, or connecting it to
    /// something else), which ends the wait. Returns whether to go on trying.
    async fn pause(
        &mut self,
        pane: PaneId,
        delay: Duration,
        requests: &mut UnboundedReceiver<Request>,
    ) -> bool {
        let wait = tokio::time::sleep(delay);
        tokio::pin!(wait);
        loop {
            tokio::select! {
                () = &mut wait => return true,
                request = requests.recv() => {
                    let Some(request) = request else {
                        return false;
                    };
                    let gives_up = matches!(
                        &request,
                        Request::Disconnect { pane: target }
                        | Request::Connect { pane: target, .. }
                        | Request::OpenLocal { pane: target, .. }
                            if *target == pane
                    );
                    self.backlog.push_back(request);
                    if gives_up {
                        return false;
                    }
                }
            }
        }
    }

    /// One attempt at one address: connect, log in, learn what the server
    /// can do, send the site's login commands, enter its directory.
    async fn open_session(
        events: Events,
        pane: PaneId,
        spec: &ConnectionSpec,
        host: &str,
        port: u16,
    ) -> Result<(Session, Vec<u8>), FtpError> {
        let observer = Arc::new(PaneObserver { pane, events });
        let security = match spec.protection {
            Protection::None => Security::None,
            Protection::Explicit(mechanism) => Security::Explicit {
                tls: Arc::new(RustlsSession::new(host, &spec.trust)?),
                mechanism,
            },
            Protection::Implicit => Security::Implicit {
                tls: Arc::new(RustlsSession::new(host, &spec.trust)?),
            },
        };
        let mut session =
            Session::connect(host, port, security, spec.session.clone(), observer).await?;
        let account = (!spec.account.is_empty()).then_some(spec.account.as_str());
        session.login(&spec.user, &spec.password, account).await?;
        session.negotiate().await?;
        for command in &spec.login_commands {
            let command = command.trim();
            // A site command that fails is shown in the log and no more: the
            // login itself succeeded.
            if !command.is_empty() {
                session.raw(command).await?;
            }
        }
        if !spec.remote_path.is_empty() {
            session.cwd(&spec.remote_path).await?;
        }
        let path = session.pwd().await?;
        Ok((session, path))
    }

    async fn change_directory(&mut self, pane: PaneId, target: &[u8]) {
        let outcome = match self.pane(pane) {
            Pane::Empty => return,
            Pane::Local { path, .. } => {
                let target = String::from_utf8_lossy(target).into_owned();
                let next = if target == ".." {
                    path.parent().map(Path::to_path_buf)
                } else {
                    Some(path.join(target))
                };
                match next {
                    Some(next) if next.is_dir() => {
                        *path = next;
                        Ok(())
                    }
                    Some(next) => Err(format!("{} is not a directory", next.display())),
                    None => Ok(()),
                }
            }
            Pane::Remote { session, path, .. } => {
                let moved = if target == b".." {
                    session.cdup().await
                } else {
                    session.cwd(target).await
                };
                match moved {
                    Ok(()) => session
                        .pwd()
                        .await
                        .map(|current| *path = current)
                        .map_err(|error| error.to_string()),
                    Err(error) => Err(error.to_string()),
                }
            }
        };
        match outcome {
            Ok(()) => self.refresh(pane).await,
            Err(message) => self.fail(Some(pane), message),
        }
    }

    async fn refresh(&mut self, pane: PaneId) {
        let listed = match self.pane(pane) {
            Pane::Empty => return,
            Pane::Local { path, entries } => match list_local(path) {
                Ok(found) => {
                    entries.clone_from(&found);
                    Ok((path.to_string_lossy().into_owned().into_bytes(), found))
                }
                Err(error) => Err(format!("{}: {error}", path.display())),
            },
            Pane::Remote {
                session,
                path,
                entries,
                ..
            } => match session.list(None).await {
                Ok(listing) => {
                    entries.clone_from(&listing.entries);
                    Ok((path.clone(), listing.entries))
                }
                Err(error) => Err(error.to_string()),
            },
        };
        match listed {
            Ok((path, entries)) => self.events.send(Event::Listing {
                pane,
                path,
                entries,
            }),
            Err(message) => self.fail(Some(pane), message),
        }
    }

    async fn transfer(&mut self, from: PaneId, name: &[u8]) {
        let to = from.other();
        let id = self.next_id;
        self.next_id += 1;

        let entry = match self.pane(from) {
            Pane::Empty => None,
            Pane::Local { entries, .. } | Pane::Remote { entries, .. } => {
                entries.iter().find(|entry| entry.name == name).cloned()
            }
        };
        let label = |pane: &Pane| match pane {
            Pane::Empty => String::new(),
            Pane::Local { path, .. } => path.to_string_lossy().into_owned(),
            Pane::Remote { host, .. } => host.clone(),
        };
        let (source, target) = {
            let [left, right] = &self.panes;
            let (a, b) = if from == PaneId::Left {
                (left, right)
            } else {
                (right, left)
            };
            (label(a), label(b))
        };
        let kind = {
            let [left, right] = &self.panes;
            let (a, b) = if from == PaneId::Left {
                (left, right)
            } else {
                (right, left)
            };
            match (a, b) {
                (Pane::Remote { .. }, Pane::Local { .. }) => TransferKind::Download,
                (Pane::Local { .. }, Pane::Remote { .. }) => TransferKind::Upload,
                (Pane::Remote { .. }, Pane::Remote { .. }) => TransferKind::SiteToSite,
                (Pane::Local { .. }, Pane::Local { .. }) => TransferKind::LocalCopy,
                _ => return self.fail(Some(to), "The other pane shows nothing to transfer to."),
            }
        };

        self.events.send(Event::TransferQueued {
            id,
            name: name.to_vec(),
            kind,
            source,
            target,
            size: entry.as_ref().and_then(|entry| entry.size),
        });
        if entry
            .as_ref()
            .is_some_and(|entry| entry.kind == EntryKind::Directory)
        {
            let reason = "Folders cannot be transferred yet.".to_owned();
            return self.events.send(Event::TransferFailed { id, reason });
        }

        let progress = Progress {
            id,
            events: self.events.clone(),
            bytes: 0,
            last: Instant::now(),
        };
        let outcome = self.run_transfer(from, name, progress).await;
        match outcome {
            Ok(()) => self.events.send(Event::TransferDone { id }),
            Err(reason) => {
                self.events.log(
                    None,
                    LogKind::Error,
                    format!("{}: {reason}", String::from_utf8_lossy(name)),
                );
                self.events.send(Event::TransferFailed { id, reason });
            }
        }
    }

    async fn run_transfer(
        &mut self,
        from: PaneId,
        name: &[u8],
        progress: Progress,
    ) -> Result<(), String> {
        let [left, right] = &mut self.panes;
        let (source, target) = if from == PaneId::Left {
            (left, right)
        } else {
            (right, left)
        };
        let text = |error: FtpError| error.to_string();
        let local_name = String::from_utf8_lossy(name).into_owned();

        match (source, target) {
            (Pane::Remote { session, .. }, Pane::Local { path, .. }) => {
                let destination = path.join(&local_name);
                let file = tokio::fs::File::create(&destination)
                    .await
                    .map_err(|error| format!("{}: {error}", destination.display()))?;
                let mut sink = Counting {
                    inner: file,
                    progress,
                };
                session
                    .retrieve(name, 0, &mut sink)
                    .await
                    .map(drop)
                    .map_err(text)
            }
            (Pane::Local { path, .. }, Pane::Remote { session, .. }) => {
                let origin = path.join(&local_name);
                let file = tokio::fs::File::open(&origin)
                    .await
                    .map_err(|error| format!("{}: {error}", origin.display()))?;
                let mut source = Counting {
                    inner: file,
                    progress,
                };
                session
                    .store(name, 0, &mut source)
                    .await
                    .map(drop)
                    .map_err(text)
            }
            (
                Pane::Remote {
                    session: source, ..
                },
                Pane::Remote {
                    session: target, ..
                },
            ) => {
                // Encrypt between the servers whenever both control connections are encrypted.
                let options = FxpOptions {
                    protect: source.is_secure() && target.is_secure(),
                    ..FxpOptions::default()
                };
                fxp::transfer(source, target, name, name, &options)
                    .await
                    .map(drop)
                    .map_err(|error| error.to_string())
            }
            (Pane::Local { path: source, .. }, Pane::Local { path: target, .. }) => {
                tokio::fs::copy(source.join(&local_name), target.join(&local_name))
                    .await
                    .map(drop)
                    .map_err(|error| error.to_string())
            }
            _ => Err("Nothing to transfer from or to.".to_owned()),
        }
    }
}

/// Lists a local directory in the same shape as a remote listing.
fn list_local(path: &Path) -> std::io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in std::fs::read_dir(path)? {
        let item = item?;
        // An entry that vanished or cannot be read is skipped, not fatal.
        let Ok(metadata) = item.metadata() else {
            continue;
        };
        let kind = if metadata.is_dir() {
            EntryKind::Directory
        } else if metadata.file_type().is_symlink() {
            EntryKind::Symlink
        } else {
            EntryKind::File
        };
        let mut entry = Entry::new(
            item.file_name().to_string_lossy().into_owned().into_bytes(),
            kind,
        );
        entry.size = metadata.is_file().then_some(metadata.len());
        entry.modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|since| ListingTime::from_unix_seconds(since.as_secs()));
        entries.push(entry);
    }
    Ok(entries)
}

/// Reports bytes moved, at most a few times per second.
struct Progress {
    id: u64,
    events: Events,
    bytes: u64,
    last: Instant,
}

impl Progress {
    const INTERVAL: Duration = Duration::from_millis(150);

    fn add(&mut self, bytes: usize) {
        self.bytes += bytes as u64;
        if self.last.elapsed() >= Self::INTERVAL {
            self.last = Instant::now();
            self.events.send(Event::TransferProgress {
                id: self.id,
                bytes: self.bytes,
            });
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // The final count, so the interface does not stop short of the total.
        self.events.send(Event::TransferProgress {
            id: self.id,
            bytes: self.bytes,
        });
    }
}

/// Counts the bytes that pass through a file being read or written.
struct Counting<T> {
    inner: T,
    progress: Progress,
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Counting<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let written = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(count)) = written {
            self.progress.add(count);
        }
        written
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Counting<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.inner).poll_read(cx, buf);
        if let Poll::Ready(Ok(())) = read {
            self.progress.add(buf.filled().len() - before);
        }
        read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightfxp_proto::ReplyParser;

    fn rejected(line: &[u8]) -> FtpError {
        let reply = ReplyParser::new().push_line(line).unwrap().unwrap();
        FtpError::rejected("USER someone", &reply)
    }

    #[test]
    fn only_failures_that_could_end_differently_are_retried() {
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert!(worth_retrying(&FtpError::Io(refused)));
        assert!(worth_retrying(&FtpError::Closed));
        assert!(worth_retrying(&FtpError::Timeout {
            doing: "connecting",
            after: Duration::from_secs(1),
        }));
        assert!(worth_retrying(&rejected(b"421 Too many users, try later")));

        assert!(!worth_retrying(&rejected(b"530 Login incorrect")));
        assert!(!worth_retrying(&rejected(b"550 No such directory")));
        assert!(!worth_retrying(&FtpError::DataBeforeTls));
    }
}
