// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine as a service: requests in, events out.
//!
//! The interface never touches the network. It sends [`Request`]s and draws
//! whatever the [`Event`]s say; the command-line client does the same.
//! Two panes exist, each showing either a local directory or a remote site.
//!
//! Transfers go through the queue, worked from the top one item at a time,
//! as in FlashFXP. While an item is being worked on the two connections are
//! lent to it: the queue can still be edited, stopped or aborted, but the
//! panes cannot browse until the item ends.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lightfxp_config::Settings;
use lightfxp_config::choices::{OnComplete, TransferMode};
use lightfxp_ftp::{Destination, FtpError, Observer, Security, Session};
use lightfxp_net::{
    Fingerprint, IdentServer, Identity, RustlsSession, TlsError, TlsSession, TrustPolicy,
};
use lightfxp_proto::{Entry, EntryKind, ListingTime, Reply};
use lightfxp_sftp::{SftpError, SftpSession};
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;

use crate::decide::{Facts, retries};
use crate::limit::{Limiter, is_local_network};
use crate::link::{LinkError, Remote, enter_sftp};
use crate::queue::{
    Direction, Item, Location, Move, Name, Next, Place, Position, Queue, State, Synchronization,
    Work,
};
use crate::runner::{self, Answer, Ends, Link, Outcome, Report, Shared, target_name};
use crate::search::{Criteria, Hit};
use crate::spec::{ConnectionSpec, LEGACY_TLS_AVAILABLE, LegacyTls, Protection};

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

    /// The two panes, left first.
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];
}

/// Something that moves a file or a folder of this computer to the
/// system's bin, or says why it could not.
pub type Bin = fn(&std::path::Path) -> Result<(), String>;

/// What the interface asks of the engine.
#[derive(Debug)]
pub enum Request {
    /// FlashFXP `app.browser.delete.recycle`: what to move things to the
    /// bin with, when the preferences say that is where local deletions
    /// go. Until one is given they are removed for good: only the program
    /// a person runs has the person's bin to put things in.
    UseBin(Option<Bin>),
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
    /// Send a command as typed.
    Raw {
        /// The pane, which must show a site.
        pane: PaneId,
        /// The command line.
        line: String,
    },
    /// Delete entries of a pane's current directory, at once: files, and
    /// folders with all they hold.
    Delete {
        /// The pane.
        pane: PaneId,
        /// The names, as listed.
        names: Vec<Vec<u8>>,
    },
    /// Rename an entry of a pane's current directory, or move it: a new
    /// name with a path in it is a place to move to.
    Rename {
        /// The pane.
        pane: PaneId,
        /// The name, as listed.
        from: Vec<u8>,
        /// The new name, or a path.
        to: Vec<u8>,
    },
    /// Make a folder in a pane's current directory. With FlashFXP's "Enter
    /// folder after create" the pane then shows it.
    MakeFolder {
        /// The pane.
        pane: PaneId,
        /// Its name.
        name: Vec<u8>,
    },
    /// FlashFXP "Transfer selected": queue entries of one pane's current
    /// directory for the other pane's, and start the queue.
    Transfer {
        /// The pane the entries are in.
        from: PaneId,
        /// Their names.
        names: Vec<Vec<u8>>,
    },
    /// FlashFXP "Queue selected": the same, without starting.
    Enqueue {
        /// The pane the entries are in.
        from: PaneId,
        /// Their names.
        names: Vec<Vec<u8>>,
    },
    /// Add items made elsewhere: deletions, renames, commands.
    AddItems {
        /// The items.
        items: Vec<Item>,
        /// Where they go.
        position: Position,
    },
    /// Replace the queue with the contents of a queue file.
    LoadQueue {
        /// The text of the file.
        text: String,
    },
    /// Queue files and folders of this computer, wherever they are, for the
    /// place a pane shows: what is dropped on a pane from the system's
    /// file manager.
    EnqueueLocal {
        /// The pane they are for.
        to: PaneId,
        /// What to queue.
        paths: Vec<PathBuf>,
        /// FlashFXP "Transfer": also start the queue.
        start: bool,
    },
    /// Queue entries of one pane's directory for the other pane's, each
    /// followed by its deletion from where it was, and start the queue:
    /// FlashFXP "Local to Local: Move". Nothing is deleted whose transfer failed.
    Move {
        /// The pane the entries are in.
        from: PaneId,
        /// Their names.
        names: Vec<Vec<u8>>,
    },
    /// FlashFXP "Save Queue": write the queue, as it is now, to a file.
    /// Answered with [`Event::QueueSaved`].
    SaveQueue {
        /// The file. Folders on the way are made.
        to: PathBuf,
    },
    /// FlashFXP "Transfer": work through the queue.
    Start,
    /// FlashFXP "Stop queue after current transfer".
    StopAfterCurrent,
    /// FlashFXP "Abort": stop now, in the middle of the item if need be.
    Abort,
    /// Remove items from the queue.
    RemoveItems(Vec<u64>),
    /// FlashFXP "Clear".
    ClearQueue,
    /// FlashFXP "Move".
    MoveItems {
        /// The items.
        ids: Vec<u64>,
        /// Which way.
        how: Move,
    },
    /// FlashFXP "Double Click > Queue List": show, in the panes that are
    /// at those places, the folder an item comes from, the one it goes to,
    /// or both. An end no pane is at is left alone.
    Reveal {
        /// The item.
        id: u64,
        /// Show where it comes from.
        source: bool,
        /// Show where it goes.
        target: bool,
    },
    /// Fetch one file of the site a pane shows into a file of this
    /// computer, at once and outside the queue: what viewing and editing a
    /// file of a site begin with. Answered with [`Event::Fetched`].
    Fetch {
        /// The pane.
        pane: PaneId,
        /// The file on the site, by its full path.
        path: Vec<u8>,
        /// Where to put it. Folders on the way are made.
        to: PathBuf,
    },
    /// Send one file of this computer to a path on the site a pane shows,
    /// at once and outside the queue, in the place of what is there: what
    /// an edited file goes back with. Answered with [`Event::PutBack`].
    PutBack {
        /// The pane.
        pane: PaneId,
        /// The file on this computer.
        from: PathBuf,
        /// Where it goes on the site, by its full path.
        path: Vec<u8>,
        /// FlashFXP "Create a backup copy of original file on upload":
        /// the full path what is there now is renamed to first.
        keep_as: Option<Vec<u8>>,
    },
    /// FlashFXP "Queue > Schedule At..": start the queue by itself at a
    /// moment to come. Replaces a schedule made before.
    Schedule(Schedule),
    /// Forget the schedule: the queue starts when someone starts it.
    Unschedule,
    /// FlashFXP "Tools > Server File Search": look through the folders of
    /// the site a pane shows. What is found arrives as it is found.
    Search {
        /// The pane.
        pane: PaneId,
        /// What to look for.
        criteria: Box<Criteria>,
    },
    /// Stop the search in progress.
    StopSearch,
    /// Queue what a search found in a pane's site, for the place the other
    /// pane shows.
    EnqueueFound {
        /// The pane the search was made in.
        from: PaneId,
        /// What to queue.
        hits: Vec<Hit>,
        /// FlashFXP "Transfer": also start the queue.
        start: bool,
    },
    /// FlashFXP "Failed > Reset Selected".
    ResetItems(Vec<u64>),
    /// FlashFXP "Failed > Reset All Failed".
    ResetAllFailed,
    /// FlashFXP "Failed > Clear All Failed".
    ClearFailed,
    /// FlashFXP "Failed > Mark As Failed".
    MarkFailed(Vec<u64>),
    /// The answer to an [`Event::Ask`].
    Answer(Answer),
    /// The preferences, when the application starts and whenever they change.
    Configure {
        /// The preferences.
        settings: Box<Settings>,
        /// Where the queue is saved as it changes, if anywhere.
        autosave: Option<PathBuf>,
    },
    /// FlashFXP's `Delay` in a custom command: do nothing for a while, so
    /// that what was asked before has time to take effect. Never more than
    /// a minute.
    Wait(Duration),
    /// FlashFXP "Session > Transfer Mode".
    SetTransferMode(TransferMode),
    /// FlashFXP "Session > Speed Limits": limits for this session, in KB/s,
    /// that override the preferences and the sites'. `None` removes one.
    SetSpeedLimits {
        /// For downloads.
        download: Option<u32>,
        /// For uploads.
        upload: Option<u32>,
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

/// What a queue item is, for display.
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
    /// A deletion, a rename or a command.
    Action,
}

/// Where a queue item stands, for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemState {
    /// Not started, or to be tried again.
    Waiting,
    /// Being worked on.
    Active,
    /// Finished. The item has left the queue.
    Done,
    /// Left alone, and why. The item has left the queue.
    Skipped(String),
    /// Given up on, and why.
    Failed(String),
}

/// A queue item as the interface shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    /// Identifies the item in later events and in requests.
    pub id: u64,
    /// File or folder name, or the command.
    pub name: String,
    /// What it is.
    pub kind: TransferKind,
    /// Whether it is a folder still to be opened.
    pub folder: bool,
    /// Where it comes from.
    pub source: String,
    /// Where it goes.
    pub target: String,
    /// Size in bytes, when known.
    pub size: Option<u64>,
    /// Where it stands.
    pub state: ItemState,
}

impl ItemView {
    fn of(item: &Item) -> Self {
        let place = |location: &Location| match &location.place {
            Place::Local => location.path.lossy(),
            Place::Site { name, .. } => name.clone(),
        };
        let (source, target, size, folder) = match &item.work {
            Work::Transfer {
                source,
                target,
                size,
                folder,
                ..
            } => (place(source), place(target), *size, *folder),
            Work::Delete { at, folder, .. } => (place(at), String::new(), None, *folder),
            Work::Rename { place, to, .. } => (place.to_string(), to.lossy(), None, false),
            Work::Command { place, .. } => (place.to_string(), String::new(), None, false),
        };
        Self {
            id: item.id,
            name: item.work.label(),
            kind: match item.work.direction() {
                Some(Direction::Download) => TransferKind::Download,
                Some(Direction::Upload) => TransferKind::Upload,
                Some(Direction::SiteToSite) => TransferKind::SiteToSite,
                Some(Direction::LocalCopy) => TransferKind::LocalCopy,
                None => TransferKind::Action,
            },
            folder,
            source,
            target,
            size,
            state: match &item.state {
                State::Waiting => ItemState::Waiting,
                State::Active => ItemState::Active,
                State::Failed(reason) => ItemState::Failed(reason.clone()),
            },
        }
    }
}

/// FlashFXP "Queue > Schedule At..": when the queue is to be started by
/// itself, and what happens around that run. Times are seconds since 1970
/// UTC. The program has to be running when the moment comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    /// FlashFXP "Start on". A moment already past starts the queue at once.
    pub start: u64,
    /// FlashFXP "Stop Queue if not completed by": the run is stopped at
    /// this moment if it is still going, and what was to happen at its
    /// end happens then.
    pub stop_by: Option<u64>,
    /// FlashFXP "On Transfer Complete" for this run, in place of the
    /// preferences' choice.
    pub on_complete: Option<OnComplete>,
}

/// What the engine tells the interface.
#[derive(Debug, Clone)]
pub enum Event {
    /// A pane now shows something.
    PaneOpened {
        /// The pane.
        pane: PaneId,
        /// The site's name, or empty for a local directory.
        title: String,
        /// How it is protected.
        security: PaneSecurity,
    },
    /// A pane shows nothing any more.
    PaneClosed {
        /// The pane.
        pane: PaneId,
    },
    /// The connection of a pane was found to be gone. The pane goes on
    /// showing its site: the connection is made again when it is needed.
    ConnectionLost {
        /// The pane.
        pane: PaneId,
    },
    /// FlashFXP "Send anti-idle keep alive": the site of a pane was just
    /// told that the program is still there.
    KeptAlive {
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
    /// A [`Request::SaveQueue`] ended: how many items were written, or why
    /// the file was not.
    QueueSaved {
        /// The file.
        to: PathBuf,
        /// The number of items in it.
        outcome: Result<usize, String>,
    },
    /// A [`Request::Fetch`] ended: the file is there, or why it is not.
    Fetched {
        /// The pane.
        pane: PaneId,
        /// The file on the site.
        path: Vec<u8>,
        /// Where it was to be put.
        to: PathBuf,
        /// Whether it is there.
        outcome: Result<(), String>,
    },
    /// A [`Request::PutBack`] ended: the file is on the site, or why not.
    PutBack {
        /// The pane.
        pane: PaneId,
        /// The file on the site.
        path: Vec<u8>,
        /// The file of this computer that was sent.
        from: PathBuf,
        /// Whether it arrived.
        outcome: Result<(), String>,
    },
    /// The schedule in force changed: the one given, or none any more
    /// (taken back, or its moment came).
    Scheduled(Option<Schedule>),
    /// The moment of the schedule came and the queue was started.
    ScheduleStarted,
    /// A scheduled run was stopped because its time was up.
    ScheduleStopped,
    /// A search is now looking in this folder.
    SearchLooking {
        /// The pane.
        pane: PaneId,
        /// The folder.
        folder: Vec<u8>,
    },
    /// A search found these in one folder.
    SearchFound {
        /// The pane.
        pane: PaneId,
        /// What was found.
        hits: Vec<Hit>,
    },
    /// A search is over.
    SearchEnded {
        /// The pane.
        pane: PaneId,
        /// How many folders were looked in.
        folders: usize,
        /// How many entries were found.
        found: usize,
        /// How many folders could not be listed and were passed over.
        unreadable: usize,
        /// Whether it was stopped before it had looked everywhere.
        stopped: bool,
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
    /// A site offers only protocol versions or ciphers that the default TLS
    /// backend refuses. Connecting again with the spec marked as legacy
    /// ([`ConnectionSpec::allow_legacy_tls`]) reaches it with the legacy
    /// backend. Sent only by a build that has that backend.
    EncryptionRefused {
        /// The pane that was connecting.
        pane: PaneId,
        /// The connection that was being made.
        spec: Box<ConnectionSpec>,
        /// The host that was being connected to.
        host: String,
        /// What the handshake failed with.
        reason: String,
    },
    /// An SFTP site presented a host key that is not among the ones
    /// accepted for it. When no key was ever accepted (`changed` is false),
    /// connecting again with the key among the spec's host keys accepts it.
    /// When another key was accepted before, this is what an interception
    /// looks like: the connection stays refused until someone removes the
    /// old key from the site on purpose.
    HostKeyRefused {
        /// The pane that was connecting.
        pane: PaneId,
        /// The connection that was being made.
        spec: Box<ConnectionSpec>,
        /// The host that presented the key.
        host: String,
        /// The key's algorithm, such as `ssh-ed25519`.
        algorithm: String,
        /// SHA-256 of the key, as OpenSSH prints it.
        fingerprint: String,
        /// Whether another key had been accepted for the site before.
        changed: bool,
    },
    /// A request could not be carried out.
    Failed {
        /// The pane it concerned, if any.
        pane: Option<PaneId>,
        /// What happened.
        message: String,
    },
    /// Items joined the queue at this index.
    QueueAdded {
        /// The index of the first.
        at: usize,
        /// The items, in order.
        items: Vec<ItemView>,
    },
    /// Items left the queue without being done.
    QueueRemoved {
        /// Which.
        ids: Vec<u64>,
    },
    /// The order of the queue changed: every item, in the new order.
    QueueOrder {
        /// The identifiers, in order.
        ids: Vec<u64>,
    },
    /// FlashFXP `DirSizeWorker`: how much a folder of this computer that
    /// waits in the queue holds.
    ItemSize {
        /// The item.
        id: u64,
        /// The total size of the files under the folder, in bytes.
        size: u64,
    },
    /// An item changed state.
    ItemState {
        /// The item.
        id: u64,
        /// Its new state.
        state: ItemState,
    },
    /// Bytes moved so far for the item being worked on, and the speed.
    Progress {
        /// The item.
        id: u64,
        /// Bytes at the destination.
        bytes: u64,
        /// How many of them were there before this transfer began: more
        /// than none when it resumed a file.
        resumed_from: u64,
        /// Bytes per second over the last moments.
        bytes_per_second: u64,
    },
    /// The queue started or stopped being worked on.
    QueueRunning(bool),
    /// The queue was worked through to the end.
    QueueFinished {
        /// FlashFXP "On Transfer Complete". Disconnecting has been done;
        /// anything else is the application's to do.
        action: OnComplete,
        /// Items done.
        done: usize,
        /// Items given up on.
        failed: usize,
        /// Items left alone.
        skipped: usize,
    },
    /// A file exists at the destination and the rules say to ask. Answer
    /// with [`Request::Answer`].
    Ask {
        /// The item.
        id: u64,
        /// Its name.
        name: String,
        /// What is known about the source.
        source: Facts,
        /// What is known about the file already at the destination.
        target: Facts,
        /// After this many seconds the file is overwritten; zero waits for ever.
        timeout_seconds: u32,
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
    let (measured, measures) = unbounded_channel();
    let service = Service {
        slots: [Slot::default(), Slot::default()],
        events: Events {
            sender: outgoing,
            wake,
        },
        backlog: VecDeque::new(),
        deferred: Vec::new(),
        schedule: None,
        scheduled_run: None,
        given_up_upload: None,
        arrived: None,
        bin: None,
        measured,
        measures,
        queue: Queue::new(),
        settings: Arc::new(Settings::new()),
        mode: TransferMode::Auto,
        limits: Limits::default(),
        autosave: None,
        unsaved: false,
        running: false,
        stop_after_current: false,
        retried_failed: false,
        tally: Tally::default(),
        job: None,
        ident: None,
    };
    tokio::spawn(service.run(incoming));
    Engine { requests, events }
}

/// Where events go. Only the engine can send through it.
#[derive(Clone)]
pub struct Events {
    sender: UnboundedSender<Event>,
    wake: Wake,
}

impl Events {
    pub(crate) fn send(&self, event: Event) {
        // The interface going away is not an error worth reporting to anyone.
        let _ = self.sender.send(event);
        (self.wake)();
    }

    pub(crate) fn log(&self, pane: Option<PaneId>, kind: LogKind, text: impl Into<String>) {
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

/// The TLS backend for a connection: the default one, or for a site marked
/// as legacy the one that still speaks old protocols.
fn tls_for(
    spec: &ConnectionSpec,
    host: &str,
    observer: &dyn Observer,
) -> Result<Arc<dyn TlsSession>, FtpError> {
    if spec.legacy.is_some() {
        observer.note(
            "This site is marked as legacy: using encryption that is no longer considered secure.",
        );
    }
    Ok(tls_backend(host, &spec.trust, spec.legacy.as_ref())?)
}

/// The TLS state for one session with `host`: the default backend, or with
/// `legacy` the one that still speaks old protocol versions and ciphers.
/// A build made without the legacy backend refuses the second.
pub fn tls_backend(
    host: &str,
    trust: &TrustPolicy,
    legacy: Option<&LegacyTls>,
) -> Result<Arc<dyn TlsSession>, TlsError> {
    let Some(legacy) = legacy else {
        return Ok(Arc::new(RustlsSession::new(host, trust)?));
    };
    #[cfg(feature = "legacy-tls")]
    {
        use lightfxp_config::choices::TlsFloor;
        use lightfxp_legacy_tls::{LegacyOptions, OldestVersion, OpenSslSession};
        let options = LegacyOptions {
            oldest: match legacy.oldest {
                TlsFloor::Tls10 => OldestVersion::Tls10,
                TlsFloor::Tls11 => OldestVersion::Tls11,
                TlsFloor::Tls12 | TlsFloor::Tls13 => OldestVersion::Tls12,
            },
            ciphers: legacy.ciphers.clone(),
        };
        Ok(Arc::new(OpenSslSession::new(host, trust, &options)?))
    }
    #[cfg(not(feature = "legacy-tls"))]
    {
        let _ = legacy;
        Err(TlsError::Configuration(
            "this build was made without the legacy TLS backend".to_owned(),
        ))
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

/// Whether a login was refused because the account already has as many
/// connections as it may: glftpd's "restricted to N simultaneous logins".
fn is_login_limit(error: &FtpError) -> bool {
    matches!(
        error,
        FtpError::Rejected { code: 530, text, .. }
            if text.to_ascii_lowercase().contains("simultaneous login")
    )
}

/// The same for either kind of site.
fn worth_another_attempt(error: &LinkError) -> bool {
    match error {
        LinkError::Ftp(error) => worth_retrying(error),
        LinkError::Sftp(error) => error.is_transient(),
    }
}

/// What a pane shows.
#[derive(Default)]
enum View {
    #[default]
    Empty,
    Local {
        path: PathBuf,
        entries: Vec<Entry>,
    },
    Remote {
        /// What identifies the site in queue items.
        key: String,
        name: String,
        path: Vec<u8>,
        entries: Vec<Entry>,
    },
}

/// One pane: what it shows, and the connection behind it.
#[derive(Default)]
struct Slot {
    view: View,
    /// The folder was just entered, not asked to be listed afresh: what
    /// is remembered about it will do. Taken back at the next listing.
    may_use_cache: bool,
    /// The connection. Absent while lent to the item being worked on, and
    /// after it was lost.
    link: Option<Link>,
    /// How to connect again.
    spec: Option<Box<ConnectionSpec>>,
    /// When the connection was last used, for keep-alives.
    used: Option<Instant>,
    /// When keep-alives began, to stop them after a while.
    idle_since: Option<Instant>,
}

/// Session speed limits, which override everything else.
#[derive(Default)]
struct Limits {
    download: Option<u32>,
    upload: Option<u32>,
}

#[derive(Default, Clone, Copy)]
struct Tally {
    done: usize,
    failed: usize,
    skipped: usize,
}

/// The item being worked on.
struct Job {
    id: u64,
    handle: JoinHandle<JobEnd>,
    cancel: Arc<Notify>,
    answers: UnboundedSender<Answer>,
}

struct JobEnd {
    links: [Option<Link>; 2],
    /// `None` when the job was cancelled.
    outcome: Option<Outcome>,
}

struct Service {
    slots: [Slot; 2],
    events: Events,
    /// Requests that arrived while one was being carried out and wait their turn.
    backlog: VecDeque<Request>,
    /// Requests that have to wait for the item being worked on to end.
    deferred: Vec<Request>,
    /// The schedule waiting for its moment.
    schedule: Option<Schedule>,
    /// What a run started by a schedule goes by until it ends: when to
    /// stop it, and what to do at its end.
    scheduled_run: Option<(Option<u64>, Option<OnComplete>)>,
    /// Where the upload just given up on was going, when the preferences
    /// say to remove the folder if that left it empty.
    given_up_upload: Option<Location>,
    /// What moves local files to the system's bin, when there is one.
    bin: Option<Bin>,
    /// Where the sizes of local folders arrive once worked out: the item
    /// and the bytes.
    measured: UnboundedSender<(u64, u64)>,
    measures: UnboundedReceiver<(u64, u64)>,
    /// Where the file just transferred went, when that is a site: a pane
    /// that shows the folder may want to show the file at once.
    arrived: Option<Location>,
    queue: Queue,
    settings: Arc<Settings>,
    mode: TransferMode,
    limits: Limits,
    autosave: Option<PathBuf>,
    unsaved: bool,
    /// The queue is being worked through.
    running: bool,
    stop_after_current: bool,
    /// Failed items were already given their second go in this run.
    retried_failed: bool,
    tally: Tally,
    job: Option<Job>,
    /// The ident service, while it runs.
    ident: Option<IdentServer>,
}

/// Now, in seconds since 1970 UTC.
fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The key a connection goes by in queue items.
fn key_of(spec: &ConnectionSpec) -> String {
    spec.site_id.clone().unwrap_or_else(|| {
        let (host, port) = spec.endpoints.first().cloned().unwrap_or_default();
        format!("{}@{host}:{port}", spec.user)
    })
}

fn local_name(path: &Path) -> Name {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        Name(path.as_os_str().as_bytes().to_vec())
    }
    #[cfg(not(unix))]
    {
        Name(path.to_string_lossy().into_owned().into_bytes())
    }
}

impl Service {
    async fn run(mut self, mut requests: UnboundedReceiver<Request>) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            if self.running && self.job.is_none() {
                self.advance(&mut requests).await;
                continue;
            }
            if let Some(request) = self.backlog.pop_front() {
                self.handle(request, &mut requests).await;
                continue;
            }
            tokio::select! {
                end = Self::job_end(&mut self.job) => {
                    self.job_ended(end);
                    if let Some(target) = self.given_up_upload.take() {
                        self.remove_folder_left_empty(&target).await;
                    }
                    if let Some(target) = self.arrived.take() {
                        self.show_arrival(&target, &mut requests).await;
                    }
                }
                request = requests.recv() => match request {
                    Some(request) => self.handle(request, &mut requests).await,
                    None => return,
                },
                Some((id, size)) = self.measures.recv() => {
                    if self.queue.set_folder_size(id, size) {
                        self.events.send(Event::ItemSize { id, size });
                    }
                }
                _ = tick.tick() => {
                    self.follow_schedule(now_unix());
                    self.save_if_changed();
                    if self.job.is_none() {
                        self.keep_alive().await;
                    }
                }
            }
        }
    }

    /// Waits for the item being worked on to end; for ever when there is none.
    async fn job_end(job: &mut Option<Job>) -> (u64, Option<JobEnd>) {
        match job {
            Some(job) => {
                let ended = (&mut job.handle).await;
                (job.id, ended.ok())
            }
            None => std::future::pending().await,
        }
    }

    fn slot(&mut self, pane: PaneId) -> &mut Slot {
        // `index()` is 0 or 1 and the array has two elements.
        #[expect(clippy::indexing_slicing, reason = "PaneId::index is always in range")]
        &mut self.slots[pane.index()]
    }

    fn shows_site(&self, pane: PaneId) -> bool {
        matches!(
            self.slots.get(pane.index()).map(|slot| &slot.view),
            Some(View::Remote { .. })
        )
    }

    fn fail(&self, pane: Option<PaneId>, message: impl Into<String>) {
        let message = message.into();
        self.events.log(pane, LogKind::Error, message.clone());
        self.events.send(Event::Failed { pane, message });
    }

    /// Whether the pane's connection is lent to the item being worked on.
    fn lent(&self, pane: PaneId) -> bool {
        self.job.is_some() && self.shows_site(pane)
    }

    #[expect(clippy::too_many_lines, reason = "one arm per request")]
    async fn handle(&mut self, request: Request, requests: &mut UnboundedReceiver<Request>) {
        match request {
            Request::Connect { pane, .. }
            | Request::OpenLocal { pane, .. }
            | Request::Disconnect { pane }
                if self.lent(pane) =>
            {
                // The pane is in the middle of a transfer: stop it first.
                self.abort();
                self.deferred.push(request);
            }
            Request::ChangeDirectory { pane, .. }
            | Request::Refresh { pane }
            | Request::Raw { pane, .. }
            | Request::Delete { pane, .. }
            | Request::Rename { pane, .. }
            | Request::MakeFolder { pane, .. }
                if self.lent(pane) =>
            {
                self.fail(Some(pane), "This connection is busy with a transfer.");
            }
            Request::Fetch { pane, path, to } if self.lent(pane) => {
                self.events.send(Event::Fetched {
                    pane,
                    path,
                    to,
                    outcome: Err("This connection is busy with a transfer.".to_owned()),
                });
            }
            Request::PutBack {
                pane, path, from, ..
            } if self.lent(pane) => {
                self.events.send(Event::PutBack {
                    pane,
                    path,
                    from,
                    outcome: Err("This connection is busy with a transfer.".to_owned()),
                });
            }
            Request::Search { pane, .. } if self.lent(pane) => {
                self.fail(Some(pane), "This connection is busy with a transfer.");
                self.events.send(Event::SearchEnded {
                    pane,
                    folders: 0,
                    found: 0,
                    unreadable: 0,
                    stopped: true,
                });
            }
            Request::Connect { pane, spec } => self.connect(pane, spec, requests).await,
            Request::OpenLocal { pane, path } => {
                self.close(pane).await;
                self.slot(pane).view = View::Local {
                    path,
                    entries: Vec::new(),
                };
                self.events.send(Event::PaneOpened {
                    pane,
                    title: String::new(),
                    security: PaneSecurity::Local,
                });
                self.refresh(pane, requests).await;
            }
            Request::Disconnect { pane } => {
                self.close(pane).await;
                self.events.send(Event::PaneClosed { pane });
            }
            Request::ChangeDirectory { pane, path } => {
                self.change_directory(pane, &path, requests).await;
            }
            Request::Refresh { pane } => self.refresh(pane, requests).await,
            Request::Raw { pane, line } => self.raw(pane, &line, requests).await,
            Request::UseBin(bin) => self.bin = bin,
            Request::Delete { pane, names } => {
                self.operate(pane, Operation::Delete(names), requests).await;
            }
            Request::Rename { pane, from, to } => {
                self.operate(pane, Operation::Rename { from, to }, requests)
                    .await;
            }
            Request::MakeFolder { pane, name } => {
                self.operate(pane, Operation::MakeFolder(name), requests)
                    .await;
            }
            Request::Transfer { from, names } => {
                if self.enqueue(from, &names) {
                    self.start();
                }
            }
            Request::Enqueue { from, names } => {
                self.enqueue(from, &names);
            }
            Request::EnqueueLocal { to, paths, start } => {
                if self.enqueue_local(to, &paths) && start {
                    self.start();
                }
            }
            Request::Move { from, names } => {
                if self.enqueue(from, &names) {
                    self.enqueue_deletions(from, &names);
                    self.start();
                }
            }
            Request::AddItems { items, position } => self.add(items, position),
            Request::LoadQueue { text } => match Queue::from_toml(&text) {
                Ok(loaded) => {
                    let removed = self.queue.clear();
                    self.removed(removed);
                    self.add(loaded.items().to_vec(), Position::Bottom);
                }
                Err(error) => self.fail(None, error.to_string()),
            },
            Request::SaveQueue { to } => {
                let outcome = write_queue(&self.queue, &to).map(|()| self.queue.items().len());
                if let Err(message) = &outcome {
                    self.events.log(
                        None,
                        LogKind::Error,
                        format!("The queue could not be saved: {message}"),
                    );
                }
                self.events.send(Event::QueueSaved { to, outcome });
            }
            Request::Start => self.start(),
            Request::StopAfterCurrent => {
                if self.job.is_some() {
                    self.stop_after_current = true;
                } else {
                    self.stopped();
                }
            }
            Request::Abort => self.abort(),
            Request::RemoveItems(ids) => {
                let ids = self.queue.remove(&ids);
                self.removed(ids);
            }
            Request::ClearQueue => {
                let ids = self.queue.clear();
                self.removed(ids);
            }
            Request::ClearFailed => {
                let ids = self.queue.clear_failed();
                self.removed(ids);
            }
            Request::MoveItems { ids, how } => {
                if self.queue.move_items(&ids, how) {
                    self.events.send(Event::QueueOrder {
                        ids: self.queue.order(),
                    });
                    self.unsaved = true;
                }
            }
            Request::Reveal { id, source, target } => {
                self.reveal(id, source, target, requests).await;
            }
            Request::Fetch { pane, path, to } => {
                let outcome = self.fetch(pane, &path, &to, requests).await;
                if let Err(message) = &outcome {
                    self.events.log(Some(pane), LogKind::Error, message.clone());
                }
                self.events.send(Event::Fetched {
                    pane,
                    path,
                    to,
                    outcome,
                });
            }
            Request::PutBack {
                pane,
                from,
                path,
                keep_as,
            } => {
                let outcome = self
                    .put_back(pane, &from, &path, keep_as.as_deref(), requests)
                    .await;
                if let Err(message) = &outcome {
                    self.events.log(Some(pane), LogKind::Error, message.clone());
                }
                // The pane that shows the folder shows the file as it is now.
                let shows_it = matches!(&self.slot(pane).view, View::Remote { path: shown, .. }
                    if shown.as_slice() == runner::parent_of(&Name(path.clone())).as_bytes());
                self.events.send(Event::PutBack {
                    pane,
                    path,
                    from,
                    outcome,
                });
                if shows_it {
                    self.refresh(pane, requests).await;
                }
            }
            Request::Schedule(schedule) => {
                if schedule.stop_by.is_some_and(|end| end <= schedule.start) {
                    self.fail(None, "The queue cannot be stopped before it is started.");
                } else {
                    self.schedule = Some(schedule);
                    self.events.send(Event::Scheduled(Some(schedule)));
                }
            }
            Request::Unschedule => {
                if self.schedule.take().is_some() {
                    self.events.send(Event::Scheduled(None));
                }
            }
            Request::Search { pane, criteria } => self.search(pane, &criteria, requests).await,
            // Nothing is being looked for: there is nothing to stop.
            Request::StopSearch => {}
            Request::EnqueueFound { from, hits, start } => {
                if self.enqueue_found(from, &hits) && start {
                    self.start();
                }
            }
            Request::ResetItems(ids) => {
                let ids = self.queue.reset(&ids);
                self.waiting_again(&ids);
            }
            Request::ResetAllFailed => {
                let ids = self.queue.reset_all_failed();
                self.waiting_again(&ids);
            }
            Request::MarkFailed(ids) => {
                let reason = "Marked as failed";
                for id in self.queue.mark_failed(&ids, reason) {
                    self.events.send(Event::ItemState {
                        id,
                        state: ItemState::Failed(reason.to_owned()),
                    });
                }
                self.unsaved = true;
            }
            Request::Answer(answer) => {
                if let Some(job) = &self.job {
                    let _ = job.answers.send(answer);
                }
            }
            Request::Configure { settings, autosave } => {
                self.settings = Arc::new(*settings);
                self.autosave = autosave;
                // The ident service follows the preferences: always on, or
                // only while a connection is being made.
                self.ident = None;
                let ident = &self.settings.ident;
                if ident.enabled && !ident.only_while_connecting {
                    self.start_ident().await;
                }
            }
            Request::Wait(pause) => {
                tokio::time::sleep(pause.min(Duration::from_secs(60))).await;
            }
            Request::SetTransferMode(mode) => self.mode = mode,
            Request::SetSpeedLimits { download, upload } => {
                self.limits = Limits { download, upload };
            }
        }
    }

    // ---- Connections -------------------------------------------------------

    /// Closes whatever a pane shows, politely.
    async fn close(&mut self, pane: PaneId) {
        let slot = self.slot(pane);
        slot.view = View::Empty;
        slot.spec = None;
        if let Some(link) = slot.link.take() {
            link.quit().await;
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
        self.close(pane).await;
        match self.establish(pane, &spec, requests).await {
            Ok((remote, path)) => {
                let security = match &remote {
                    Remote::Ftp(session) => match session.control_tls() {
                        Some(info) => PaneSecurity::Encrypted(info.protocol.clone()),
                        None => PaneSecurity::Clear,
                    },
                    Remote::Sftp { .. } => PaneSecurity::Encrypted("SSH".to_owned()),
                };
                let key = key_of(&spec);
                let mut link =
                    Link::new(key.clone(), spec.name.clone(), remote, spec.options.clone());
                link.zone_minutes = spec.zone_minutes;
                let title = spec.name.clone();
                let slot = self.slot(pane);
                slot.view = View::Remote {
                    key,
                    name: title.clone(),
                    path,
                    entries: Vec::new(),
                };
                slot.link = Some(link);
                slot.spec = Some(spec);
                slot.used = Some(Instant::now());
                slot.idle_since = None;
                self.events.send(Event::PaneOpened {
                    pane,
                    title,
                    security,
                });
                self.refresh(pane, requests).await;
            }
            Err(Refusal::Certificate {
                host,
                fingerprint,
                reason,
            }) => {
                self.events.log(
                    Some(pane),
                    LogKind::Error,
                    format!("The server's certificate is not trusted: {reason}"),
                );
                self.events.send(Event::CertificateRefused {
                    pane,
                    spec,
                    host,
                    fingerprint,
                    reason,
                });
            }
            Err(Refusal::HostKey {
                host,
                algorithm,
                fingerprint,
                changed,
            }) => {
                self.events.log(
                    Some(pane),
                    LogKind::Error,
                    host_key_message(&host, &algorithm, &fingerprint, changed),
                );
                self.events.send(Event::HostKeyRefused {
                    pane,
                    spec,
                    host,
                    algorithm,
                    fingerprint,
                    changed,
                });
            }
            Err(Refusal::Outdated { host, reason }) => {
                self.events.log(
                    Some(pane),
                    LogKind::Error,
                    format!(
                        "{host} offers only encryption that is no longer considered secure \
                         ({reason}). Only the legacy backend can reach it."
                    ),
                );
                self.events.send(Event::EncryptionRefused {
                    pane,
                    spec,
                    host,
                    reason,
                });
            }
            Err(Refusal::Stopped) => {}
            Err(Refusal::Failed(message)) => self.fail(Some(pane), message),
        }
    }

    /// Starts the ident service, if it is not running. Not being able to is
    /// said in the log and no more: most sites never ask.
    async fn start_ident(&mut self) {
        if self.ident.is_some() {
            return;
        }
        let ident = &self.settings.ident;
        let address = std::net::SocketAddr::from(([0, 0, 0, 0], ident.port));
        let identity = Identity {
            user: ident.user.clone(),
            system: ident.system.clone(),
        };
        match IdentServer::start(address, identity).await {
            Ok(server) => {
                self.events.log(
                    None,
                    LogKind::Note,
                    format!(
                        "Ident service listening on port {}",
                        server.address().port()
                    ),
                );
                self.ident = Some(server);
            }
            Err(error) => self.events.log(
                None,
                LogKind::Error,
                format!(
                    "The ident service cannot listen on port {}: {error}",
                    ident.port
                ),
            ),
        }
    }

    /// Goes through a site's addresses until a session is open and logged
    /// in, with the ident service answering for this site meanwhile.
    async fn establish(
        &mut self,
        pane: PaneId,
        spec: &ConnectionSpec,
        requests: &mut UnboundedReceiver<Request>,
    ) -> Result<(Remote, Vec<u8>), Refusal> {
        let ident = self.settings.ident.clone();
        if ident.enabled {
            self.start_ident().await;
            if let Some(server) = &self.ident {
                // FlashFXP "Ident User ID" of the site, or the global one.
                let user = if spec.options.ident_user.is_empty() {
                    &ident.user
                } else {
                    &spec.options.ident_user
                };
                server.set_user(user);
            }
        }
        let outcome = self.attempt(pane, spec, requests).await;
        if ident.enabled && ident.only_while_connecting {
            self.ident = None;
        }
        outcome
    }

    async fn attempt(
        &mut self,
        pane: PaneId,
        spec: &ConnectionSpec,
        requests: &mut UnboundedReceiver<Request>,
    ) -> Result<(Remote, Vec<u8>), Refusal> {
        if spec.endpoints.is_empty() {
            return Err(Refusal::Failed("The site has no address.".to_owned()));
        }
        let mut last_error = String::new();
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
                    self.events
                        .log(Some(pane), LogKind::Note, "Stopped trying to connect");
                    return Err(Refusal::Stopped);
                }
            }
            for (host, port) in &spec.endpoints {
                self.events.log(
                    Some(pane),
                    LogKind::Note,
                    format!("Connecting to {host}:{port}"),
                );
                let attempt = Self::open_session(self.events.clone(), pane, spec, host, *port);
                match attempt.await {
                    Ok(opened) => return Ok(opened),
                    Err(LinkError::Ftp(FtpError::Tls(TlsError::UntrustedCertificate {
                        fingerprint,
                        reason,
                        ..
                    }))) => {
                        return Err(Refusal::Certificate {
                            host: host.clone(),
                            fingerprint,
                            reason,
                        });
                    }
                    // Nothing in common with the default backend: the legacy
                    // one may do, if the person agrees and this build has it.
                    Err(LinkError::Ftp(FtpError::Tls(TlsError::Outdated(reason))))
                        if spec.legacy.is_none() =>
                    {
                        return Err(if LEGACY_TLS_AVAILABLE {
                            Refusal::Outdated {
                                host: host.clone(),
                                reason,
                            }
                        } else {
                            Refusal::Failed(format!(
                                "{host} offers only encryption that is no longer considered \
                                 secure ({reason}), and this build was made without the legacy \
                                 TLS backend that could reach it."
                            ))
                        });
                    }
                    Err(LinkError::Sftp(SftpError::UnknownHostKey {
                        algorithm,
                        fingerprint,
                    })) => {
                        return Err(Refusal::HostKey {
                            host: host.clone(),
                            algorithm,
                            fingerprint,
                            changed: false,
                        });
                    }
                    Err(LinkError::Sftp(SftpError::ChangedHostKey {
                        algorithm,
                        fingerprint,
                    })) => {
                        return Err(Refusal::HostKey {
                            host: host.clone(),
                            algorithm,
                            fingerprint,
                            changed: true,
                        });
                    }
                    Err(error) if !worth_another_attempt(&error) => {
                        return Err(Refusal::Failed(error.to_string()));
                    }
                    Err(error) => {
                        self.events
                            .log(Some(pane), LogKind::Error, error.to_string());
                        last_error = error.to_string();
                    }
                }
            }
        }
        Err(Refusal::Failed(last_error))
    }

    /// Waits before the next attempt at connecting `pane`. Requests that
    /// arrive meanwhile are set aside for later, except one that makes the
    /// attempt pointless (disconnecting that pane, connecting it to
    /// something else, or aborting), which ends the wait. Returns whether
    /// to go on trying.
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
                    ) || matches!(request, Request::Abort);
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
    ) -> Result<(Remote, Vec<u8>), LinkError> {
        let observer = Arc::new(PaneObserver { pane, events });
        if spec.sftp.is_some() {
            return Self::open_sftp(observer, spec, host, port).await;
        }
        let (session, path) = Self::open_ftp(observer, spec, host, port).await?;
        Ok((Remote::Ftp(Box::new(session)), path))
    }

    /// The same for an SFTP site: connect, check the host key, log in, and
    /// find the directory to start in.
    async fn open_sftp(
        observer: Arc<PaneObserver>,
        spec: &ConnectionSpec,
        host: &str,
        port: u16,
    ) -> Result<(Remote, Vec<u8>), LinkError> {
        let (Some(sftp), Some(mut options)) = (&spec.sftp, spec.sftp_options()) else {
            return Err(SftpError::Ssh("not an SFTP site".to_owned()).into());
        };
        // FlashFXP "SFTP: Disable for local network transfers".
        if options.compression && sftp.no_compression_on_local_network {
            let address = match host.parse() {
                Ok(address) => Some(address),
                Err(_) if options.proxy.is_none() => tokio::net::lookup_host((host, port))
                    .await
                    .ok()
                    .and_then(|mut addresses| addresses.next())
                    .map(|address| address.ip()),
                Err(_) => None,
            };
            if address.is_some_and(is_local_network) {
                options.compression = false;
            }
        }
        if options.proxy.is_some() {
            observer.note(&format!("Connecting to {host}:{port} through the proxy"));
        }
        let session = SftpSession::connect(
            host,
            port,
            &spec.user,
            &sftp.login,
            &sftp.host_keys,
            options,
        )
        .await?;
        let (algorithm, fingerprint) = session.host_key();
        observer.note(&format!("Host key: {algorithm} {fingerprint}"));
        observer.note(&format!("Logged in as {}", spec.user));
        for command in &spec.login_commands {
            let command = command.trim();
            // Over SSH the commands sent after login are for the shell. One
            // that fails is shown in the log and no more.
            if command.is_empty() {
                continue;
            }
            observer.command(&format!("exec {command}"));
            match session.execute(command).await {
                Ok((output, _)) => output.lines().for_each(|line| observer.note(line)),
                Err(error) => observer.note(&error.to_string()),
            }
        }
        let path = if spec.remote_path.is_empty() {
            session.home().to_vec()
        } else {
            enter_sftp(&session, &spec.remote_path).await?
        };
        Ok((
            Remote::Sftp {
                session: Box::new(session),
                observer,
            },
            path,
        ))
    }

    /// Connects to one address and logs in, as the site's user or as
    /// another name given in its place.
    async fn log_in(
        observer: Arc<PaneObserver>,
        spec: &ConnectionSpec,
        host: &str,
        port: u16,
        user: Option<&str>,
    ) -> Result<Session, FtpError> {
        let security = match spec.protection {
            Protection::None => Security::None,
            Protection::Explicit(mechanism) => Security::Explicit {
                tls: tls_for(spec, host, observer.as_ref())?,
                mechanism,
            },
            Protection::Implicit => Security::Implicit {
                tls: tls_for(spec, host, observer.as_ref())?,
            },
        };
        // An FTP proxy is connected to in the site's place, and told where to
        // go as part of the login.
        let (connect_host, connect_port) = match &spec.ftp_proxy {
            Some(proxy) => (proxy.host.as_str(), proxy.port),
            None => (host, port),
        };
        let mut session = Session::connect(
            connect_host,
            connect_port,
            security,
            spec.session.clone(),
            observer,
        )
        .await?;
        let user = user.unwrap_or(&spec.user);
        let account = (!spec.account.is_empty()).then_some(spec.account.as_str());
        match &spec.ftp_proxy {
            Some(proxy) => {
                let site = Destination {
                    host,
                    port,
                    user,
                    password: &spec.password,
                };
                session.login_through(proxy, site, account).await?;
            }
            None => {
                session.login(user, &spec.password, account).await?;
            }
        }
        Ok(session)
    }

    async fn open_ftp(
        observer: Arc<PaneObserver>,
        spec: &ConnectionSpec,
        host: &str,
        port: u16,
    ) -> Result<(Session, Vec<u8>), FtpError> {
        let mut session = match Self::log_in(observer.clone(), spec, host, port, None).await {
            // FlashFXP's `!user` login for glftpd, as a site option: the
            // account has too many connections, and the server is asked to
            // drop the ones that are dead before letting this one in.
            Err(error)
                if spec.options.kill_ghost_logins
                    && spec.ftp_proxy.is_none()
                    && !spec.user.starts_with('!')
                    && is_login_limit(&error) =>
            {
                observer.note(&format!(
                    "{error}. Logging in as !{} to drop dead connections",
                    spec.user
                ));
                let user = format!("!{}", spec.user);
                // With no dead connection to drop glftpd refuses again, in
                // a reply that mixes two codes ("230- No dead connections
                // found" then "530 ...") and cannot be read as one: what is
                // worth reporting then is the refusal that started this.
                match Self::log_in(observer, spec, host, port, Some(&user)).await {
                    Ok(session) => session,
                    Err(_) => return Err(error),
                }
            }
            other => other?,
        };
        session.negotiate().await?;
        // glftpd can say, when it refuses an upload as a duplicate, which
        // other files of the folder it already has; it does not announce the
        // command, so it is asked by name.
        if session.features().xdupe() || session.server_kind().xdupe_unannounced() {
            session
                .raw(lightfxp_proto::XdupeMode::OnePerLine.command())
                .await?;
        }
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

    /// Makes sure a pane that shows a site has a working connection,
    /// connecting again where it was lost. Returns whether it has one.
    async fn ensure_link(
        &mut self,
        pane: PaneId,
        requests: &mut UnboundedReceiver<Request>,
    ) -> bool {
        let slot = self.slot(pane);
        if slot.link.as_ref().is_some_and(|link| !link.broken) {
            return true;
        }
        let (View::Remote { path, .. }, Some(spec)) = (&slot.view, slot.spec.clone()) else {
            return false;
        };
        let path = path.clone();
        slot.link = None;
        self.events.log(
            Some(pane),
            LogKind::Note,
            format!("Connecting to {} again", spec.name),
        );
        match self.establish(pane, &spec, requests).await {
            Ok((remote, _)) => {
                let mut link = Link::new(
                    key_of(&spec),
                    spec.name.clone(),
                    remote,
                    spec.options.clone(),
                );
                link.zone_minutes = spec.zone_minutes;
                // Back to where the pane was.
                link.return_to(&path).await;
                let slot = self.slot(pane);
                slot.link = Some(link);
                slot.used = Some(Instant::now());
                slot.idle_since = None;
                true
            }
            Err(Refusal::Certificate { reason, .. }) => {
                self.fail(
                    Some(pane),
                    format!("The server's certificate is not trusted: {reason}"),
                );
                false
            }
            Err(Refusal::HostKey {
                host,
                algorithm,
                fingerprint,
                changed,
            }) => {
                self.fail(
                    Some(pane),
                    host_key_message(&host, &algorithm, &fingerprint, changed),
                );
                false
            }
            Err(Refusal::Outdated { host, reason }) => {
                self.fail(
                    Some(pane),
                    format!(
                        "{host} offers only encryption that is no longer considered secure \
                         ({reason})."
                    ),
                );
                false
            }
            Err(Refusal::Stopped) => false,
            Err(Refusal::Failed(message)) => {
                self.fail(Some(pane), message);
                false
            }
        }
    }

    // ---- Browsing ----------------------------------------------------------

    /// The connection of a pane that shows a site, made again if it was
    /// lost; or why there is none.
    async fn link_of(
        &mut self,
        pane: PaneId,
        requests: &mut UnboundedReceiver<Request>,
    ) -> Result<&mut Link, String> {
        if !self.shows_site(pane) {
            return Err("This pane is not connected to a site.".to_owned());
        }
        if !self.ensure_link(pane, requests).await {
            return Err("The site could not be reached.".to_owned());
        }
        let slot = self.slot(pane);
        slot.used = Some(Instant::now());
        slot.idle_since = None;
        slot.link
            .as_mut()
            .ok_or_else(|| "The site could not be reached.".to_owned())
    }

    /// Fetches one file of a pane's site into a file of this computer, as
    /// it is, byte for byte.
    async fn fetch(
        &mut self,
        pane: PaneId,
        path: &[u8],
        to: &Path,
        requests: &mut UnboundedReceiver<Request>,
    ) -> Result<(), String> {
        use tokio::io::AsyncWriteExt as _;
        let link = self.link_of(pane, requests).await?;
        let local = |error: std::io::Error| format!("{}: {error}", to.display());
        if let Some(folder) = to.parent() {
            tokio::fs::create_dir_all(folder).await.map_err(local)?;
        }
        let mut file = tokio::fs::File::create(to).await.map_err(local)?;
        let fetched = link.download(path, 0, &mut file, false).await;
        if let Err(error) = fetched {
            drop(file);
            // Half a file is worse than none: nobody should open it.
            let _ = tokio::fs::remove_file(to).await;
            return Err(error.to_string());
        }
        file.flush().await.map_err(local)
    }

    /// Sends one file of this computer to a pane's site, in the place of
    /// what is there, which is first set aside if asked.
    async fn put_back(
        &mut self,
        pane: PaneId,
        from: &Path,
        path: &[u8],
        keep_as: Option<&[u8]>,
        requests: &mut UnboundedReceiver<Request>,
    ) -> Result<(), String> {
        let link = self.link_of(pane, requests).await?;
        let mut file = tokio::fs::File::open(from)
            .await
            .map_err(|error| format!("{}: {error}", from.display()))?;
        if let Some(aside) = keep_as {
            // Nothing there to keep is not a reason to stop.
            if let Err(error) = link.rename(path, aside).await
                && !error.is_refusal()
            {
                return Err(error.to_string());
            }
        }
        link.upload(path, 0, &mut file, false)
            .await
            .map_err(|error| error.to_string())?;
        link.arrived(path);
        Ok(())
    }

    /// FlashFXP "Tools > Server File Search": goes through the folders of
    /// the pane's site, breadth first, and reports what matches as each
    /// folder is listed. A folder that cannot be listed is passed over; a
    /// connection that is lost ends the search. Other requests wait until
    /// it is over, except the ones that make it pointless, which end it.
    async fn search(
        &mut self,
        pane: PaneId,
        criteria: &Criteria,
        requests: &mut UnboundedReceiver<Request>,
    ) {
        let (mut folders, mut found, mut unreadable, mut stopped) = (0, 0, 0, false);
        let start = match &self.slot(pane).view {
            View::Remote { path, .. } if criteria.look_in.is_empty() => Some(path.clone()),
            View::Remote { .. } => Some(criteria.look_in.clone()),
            _ => None,
        };
        let connected = if start.is_some() {
            self.ensure_link(pane, requests).await
        } else {
            self.fail(Some(pane), "This pane is not connected to a site.");
            false
        };
        let mut waiting: VecDeque<(Vec<u8>, u32)> = VecDeque::new();
        if let (Some(start), true) = (start, connected) {
            waiting.push_back((start, 1));
        } else {
            stopped = true;
        }
        let mut seen = std::collections::HashSet::new();
        let today = crate::link::today();
        while let Some((folder, level)) = waiting.pop_front() {
            if self.search_interrupted(pane, requests) {
                stopped = true;
                break;
            }
            if !seen.insert(folder.clone()) {
                continue;
            }
            self.events.send(Event::SearchLooking {
                pane,
                folder: folder.clone(),
            });
            let slot = self.slot(pane);
            let Some(link) = slot.link.as_mut() else {
                stopped = true;
                break;
            };
            slot.used = Some(Instant::now());
            slot.idle_since = None;
            let zone = link.zone_minutes;
            match link.list(&folder).await {
                Ok(entries) => {
                    folders += 1;
                    let mut hits = Vec::new();
                    for entry in entries {
                        if criteria.descends(&entry, level) {
                            waiting
                                .push_back((crate::link::joined(&folder, &entry.name), level + 1));
                        }
                        if criteria.matches(&entry, today, zone) {
                            hits.push(Hit {
                                folder: folder.clone(),
                                entry,
                            });
                        }
                    }
                    found += hits.len();
                    if !hits.is_empty() {
                        self.events.send(Event::SearchFound { pane, hits });
                    }
                }
                Err(error) if error.breaks_connection() => {
                    self.fail(Some(pane), error.to_string());
                    stopped = true;
                    break;
                }
                // No permission, or a link that led to a file: passed over.
                Err(_) => unreadable += 1,
            }
        }
        self.events.send(Event::SearchEnded {
            pane,
            folders,
            found,
            unreadable,
            stopped,
        });
    }

    /// Looks at the requests that arrived while searching. Asking to stop
    /// ends the search; so does anything that takes the pane elsewhere,
    /// which is then done next. The rest waits its turn.
    fn search_interrupted(
        &mut self,
        pane: PaneId,
        requests: &mut UnboundedReceiver<Request>,
    ) -> bool {
        while let Ok(request) = requests.try_recv() {
            if matches!(request, Request::StopSearch) {
                return true;
            }
            let ends = matches!(
                &request,
                Request::Disconnect { pane: target }
                | Request::Connect { pane: target, .. }
                | Request::OpenLocal { pane: target, .. }
                | Request::Search { pane: target, .. }
                    if *target == pane
            ) || matches!(request, Request::Abort);
            self.backlog.push_back(request);
            if ends {
                return true;
            }
        }
        false
    }

    /// Queues what a search found, each for the folder the other pane
    /// shows. Returns whether anything was queued.
    fn enqueue_found(&mut self, from: PaneId, hits: &[Hit]) -> bool {
        let (Some((source_place, _)), Some((target_place, target_path))) =
            (self.place(from), self.place(from.other()))
        else {
            self.fail(
                Some(from.other()),
                "The other pane shows nothing to transfer to.",
            );
            return false;
        };
        let options = |pane: PaneId| {
            self.slots
                .get(pane.index())
                .and_then(|slot| slot.spec.as_ref())
                .map(|spec| spec.options.clone())
        };
        let (source_options, target_options) = (options(from), options(from.other()));
        let direction = match &target_place {
            Place::Local => Direction::Download,
            Place::Site { .. } => Direction::SiteToSite,
        };
        let items: Vec<Item> = hits
            .iter()
            .map(|hit| {
                let converted = target_name(
                    &hit.entry.name,
                    direction,
                    source_options.as_ref(),
                    target_options.as_ref(),
                );
                Item::new(Work::Transfer {
                    folder: hit.entry.kind == EntryKind::Directory,
                    source: Location {
                        place: source_place.clone(),
                        path: Name::from(hit.folder.as_slice()).join(&hit.entry.name),
                    },
                    target: Location {
                        place: target_place.clone(),
                        path: target_path.join(&converted),
                    },
                    size: hit.entry.size,
                    synchronization: Synchronization::OneWay,
                })
            })
            .collect();
        if items.is_empty() {
            return false;
        }
        self.add(items, Position::Bottom);
        true
    }

    /// Takes the panes to the folders a queue item works in: each end goes
    /// to a pane that is at that end's place, and no pane serves both.
    async fn reveal(
        &mut self,
        id: u64,
        source: bool,
        target: bool,
        requests: &mut UnboundedReceiver<Request>,
    ) {
        let Some(item) = self.queue.get(id) else {
            return;
        };
        let (from, to) = match &item.work {
            Work::Transfer { source, target, .. } => (Some(source.clone()), Some(target.clone())),
            Work::Delete { at, .. } => (Some(at.clone()), None),
            Work::Rename { place, from, .. } => (
                Some(Location {
                    place: place.clone(),
                    path: from.clone(),
                }),
                None,
            ),
            Work::Command { .. } => (None, None),
        };
        let mut taken = Vec::new();
        let ends = [from.filter(|_| source), to.filter(|_| target)];
        for location in ends.into_iter().flatten() {
            let pane = PaneId::BOTH.into_iter().find(|pane| {
                let view = self.slots.get(pane.index()).map(|slot| &slot.view);
                let shown = match (&location.place, view) {
                    (Place::Local, Some(View::Local { .. })) => true,
                    (Place::Site { key, .. }, Some(View::Remote { key: shown, .. })) => {
                        key == shown
                    }
                    _ => false,
                };
                shown && !taken.contains(pane)
            });
            let Some(pane) = pane else {
                continue;
            };
            taken.push(pane);
            if self.lent(pane) {
                self.fail(Some(pane), "This connection is busy with a transfer.");
                continue;
            }
            let folder = match location.place {
                Place::Local => runner::local_path(&location.path).parent().map(local_name),
                Place::Site { .. } => Some(runner::parent_of(&location.path)),
            };
            if let Some(folder) = folder {
                self.change_directory(pane, folder.as_bytes(), requests)
                    .await;
            }
        }
    }

    async fn change_directory(
        &mut self,
        pane: PaneId,
        target: &[u8],
        requests: &mut UnboundedReceiver<Request>,
    ) {
        if self.shows_site(pane) && !self.ensure_link(pane, requests).await {
            return;
        }
        let slot = self.slot(pane);
        let outcome = match (&mut slot.view, &mut slot.link) {
            (View::Local { path, .. }, _) => {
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
            (View::Remote { path, .. }, Some(link)) => {
                slot.used = Some(Instant::now());
                slot.idle_since = None;
                match link.enter(path, target).await {
                    Ok(current) => {
                        *path = current;
                        Ok(())
                    }
                    Err(error) => Err(error.to_string()),
                }
            }
            _ => return,
        };
        match outcome {
            Ok(()) => {
                self.slot(pane).may_use_cache = true;
                self.refresh(pane, requests).await;
            }
            Err(message) => self.fail(Some(pane), message),
        }
    }

    async fn refresh(&mut self, pane: PaneId, requests: &mut UnboundedReceiver<Request>) {
        if self.shows_site(pane) && !self.ensure_link(pane, requests).await {
            return;
        }
        // `file_mem_cache`: megabytes of listings kept for a site.
        let budget = (self.settings.connection.listing_cache_megabytes as usize) << 20;
        let slot = self.slot(pane);
        let from_cache = std::mem::take(&mut slot.may_use_cache);
        let listed = match (&mut slot.view, &mut slot.link) {
            (View::Local { path, entries }, _) => match list_local(path) {
                Ok(found) => {
                    entries.clone_from(&found);
                    Ok((path.to_string_lossy().into_owned().into_bytes(), found))
                }
                Err(error) => Err(format!("{}: {error}", path.display())),
            },
            (View::Remote { path, entries, .. }, Some(link)) => {
                slot.used = Some(Instant::now());
                // FlashFXP "Cache directories": a folder gone back to is
                // shown as it was. Asking for a refresh always asks the site.
                let remembered = if from_cache { link.visited(path) } else { None };
                let listed = match remembered {
                    Some(listed) => Ok(listed),
                    None => link.list_shown(path).await,
                };
                match listed {
                    Ok(listed) => {
                        link.remember_visit(path, &listed, budget);
                        entries.clone_from(&listed);
                        Ok((path.clone(), listed))
                    }
                    Err(error) => Err(error.to_string()),
                }
            }
            _ => return,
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

    async fn raw(&mut self, pane: PaneId, line: &str, requests: &mut UnboundedReceiver<Request>) {
        if !self.shows_site(pane) {
            return self.fail(Some(pane), "This pane is not connected to a site.");
        }
        if !self.ensure_link(pane, requests).await {
            return;
        }
        // FlashFXP "Interpret ; as raw command delimiter".
        let lines: Vec<String> = if self.settings.behaviour.semicolon_separates_raw_commands {
            line.split(';').map(str::to_owned).collect()
        } else {
            vec![line.to_owned()]
        };
        let slot = self.slot(pane);
        slot.used = Some(Instant::now());
        slot.idle_since = None;
        let Some(link) = &mut slot.link else {
            return;
        };
        let mut failure = None;
        for line in lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
        {
            match link.command(line).await {
                Err(error) => {
                    failure = Some(error.to_string());
                    break;
                }
                // An FTP server's "no" is in the log already, as its reply.
                Ok(Some(refusal)) if !link.is_ftp() => {
                    failure = Some(refusal);
                    break;
                }
                Ok(_) => {}
            }
        }
        if let Some(message) = failure {
            self.fail(Some(pane), message);
        }
    }

    /// Does at once what a pane was asked about the files it shows, then
    /// shows what is there now.
    async fn operate(
        &mut self,
        pane: PaneId,
        operation: Operation,
        requests: &mut UnboundedReceiver<Request>,
    ) {
        if self.shows_site(pane) && !self.ensure_link(pane, requests).await {
            return;
        }
        let Some((place, folder)) = self.place(pane) else {
            return self.fail(Some(pane), "This pane shows nothing.");
        };
        // A name is something in the folder shown; a path says where itself.
        let within = |name: &[u8]| {
            if name.starts_with(b"/") {
                Name(name.to_vec())
            } else {
                folder.join(name)
            }
        };
        // Which of the names are folders, from the listing on screen.
        let folders: Vec<bool> = {
            let entries = match self.slots.get(pane.index()).map(|slot| &slot.view) {
                Some(View::Local { entries, .. } | View::Remote { entries, .. }) => {
                    entries.as_slice()
                }
                _ => &[],
            };
            match &operation {
                Operation::Delete(names) => names
                    .iter()
                    .map(|name| {
                        entries
                            .iter()
                            .any(|entry| entry.name == *name && entry.kind == EntryKind::Directory)
                    })
                    .collect(),
                _ => Vec::new(),
            }
        };

        let mut links = [
            self.slot(PaneId::Left).link.take(),
            self.slot(PaneId::Right).link.take(),
        ];
        let mut enter = None;
        let bin = self
            .bin
            .filter(|_| self.settings.file_browser.delete_to_bin);
        let outcome = {
            let mut ends = Ends { links: &mut links };
            match &operation {
                Operation::Delete(names) => {
                    let mut outcome = Ok(());
                    for (name, is_folder) in names.iter().zip(folders) {
                        let at = Location {
                            place: place.clone(),
                            path: within(name),
                        };
                        outcome = runner::delete_now(&at, is_folder, &mut ends, bin).await;
                        if outcome.is_err() {
                            break;
                        }
                    }
                    outcome
                }
                Operation::Rename { from, to } => {
                    runner::rename_now(&place, &within(from), &within(to), &mut ends).await
                }
                Operation::MakeFolder(name) => {
                    let at = Location {
                        place: place.clone(),
                        path: within(name),
                    };
                    let made = runner::make_folder(&at, &mut ends).await;
                    if made.is_ok() && self.settings.behaviour.enter_folder_after_create {
                        enter = Some(at.path.as_bytes().to_vec());
                    }
                    made
                }
            }
        };
        let [left, right] = links;
        self.slot(PaneId::Left).link = left;
        self.slot(PaneId::Right).link = right;
        let slot = self.slot(pane);
        slot.used = Some(Instant::now());
        slot.idle_since = None;

        if let Err(message) = outcome {
            self.fail(Some(pane), message);
        }
        // Whatever happened, the pane shows what is there now.
        match enter {
            Some(path) => self.change_directory(pane, &path, requests).await,
            None => self.refresh(pane, requests).await,
        }
    }

    /// FlashFXP "Keep Alives": a command now and then on connections that
    /// sit idle, so that the site does not hang up; given up after a while
    /// if the site says so.
    async fn keep_alive(&mut self) {
        for pane in PaneId::BOTH {
            let events = self.events.clone();
            let slot = self.slot(pane);
            let (Some(link), View::Remote { path, entries, .. }) = (&mut slot.link, &mut slot.view)
            else {
                continue;
            };
            let options = &link.options;
            if !options.keep_alive || link.broken {
                continue;
            }
            let now = Instant::now();
            let interval =
                Duration::from_secs(u64::from(options.keep_alive_interval_seconds.max(1)));
            if slot
                .used
                .is_some_and(|used| now.duration_since(used) < interval)
            {
                continue;
            }
            let since = *slot.idle_since.get_or_insert(now);
            let limit = Duration::from_secs(u64::from(options.keep_alive_stop_after_minutes) * 60);
            if !limit.is_zero() && now.duration_since(since) >= limit {
                continue;
            }
            slot.used = Some(now);
            let command = options.keep_alive_command;
            let sent = match link.keep_alive(command, path).await {
                Ok(Some(listed)) => {
                    entries.clone_from(&listed);
                    events.send(Event::Listing {
                        pane,
                        path: path.clone(),
                        entries: listed,
                    });
                    Ok(())
                }
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            };
            match sent {
                Ok(()) => events.send(Event::KeptAlive { pane }),
                Err(error) => {
                    link.broken = true;
                    events.log(
                        Some(pane),
                        LogKind::Error,
                        format!("The connection was lost: {error}"),
                    );
                    events.send(Event::ConnectionLost { pane });
                }
            }
        }
    }

    // ---- The queue ---------------------------------------------------------

    fn place(&self, pane: PaneId) -> Option<(Place, Name)> {
        match &self.slots.get(pane.index())?.view {
            View::Empty => None,
            View::Local { path, .. } => Some((Place::Local, local_name(path))),
            View::Remote {
                key, name, path, ..
            } => Some((
                Place::Site {
                    key: key.clone(),
                    name: name.clone(),
                },
                Name(path.clone()),
            )),
        }
    }

    /// Queues files and folders of this computer for the place a pane
    /// shows. Returns whether anything was queued.
    fn enqueue_local(&mut self, to: PaneId, paths: &[PathBuf]) -> bool {
        let Some((target_place, target_path)) = self.place(to) else {
            self.fail(Some(to), "This pane shows nothing to transfer to.");
            return false;
        };
        let target_options = self
            .slots
            .get(to.index())
            .and_then(|slot| slot.spec.as_ref())
            .map(|spec| spec.options.clone());
        let direction = match &target_place {
            Place::Local => Direction::LocalCopy,
            Place::Site { .. } => Direction::Upload,
        };
        let items: Vec<Item> = paths
            .iter()
            .filter_map(|path| {
                let about = std::fs::metadata(path).ok()?;
                let name = local_name(Path::new(path.file_name()?));
                let converted =
                    target_name(name.as_bytes(), direction, None, target_options.as_ref());
                Some(Item::new(Work::Transfer {
                    folder: about.is_dir(),
                    source: Location {
                        place: Place::Local,
                        path: local_name(path),
                    },
                    target: Location {
                        place: target_place.clone(),
                        path: target_path.join(&converted),
                    },
                    size: about.is_file().then_some(about.len()),
                    synchronization: Synchronization::OneWay,
                }))
            })
            .collect();
        if items.is_empty() {
            return false;
        }
        self.add(items, Position::Bottom);
        true
    }

    /// Queues the deletion of entries of a pane's directory, after what
    /// is already in the queue: the second half of a move.
    fn enqueue_deletions(&mut self, from: PaneId, names: &[Vec<u8>]) {
        let Some((place, folder)) = self.place(from) else {
            return;
        };
        let entries = match &self.slot(from).view {
            View::Local { entries, .. } | View::Remote { entries, .. } => entries.clone(),
            View::Empty => Vec::new(),
        };
        let items: Vec<Item> = names
            .iter()
            .map(|name| {
                let is_folder = entries
                    .iter()
                    .any(|entry| entry.name == *name && entry.kind == EntryKind::Directory);
                Item::new(Work::Delete {
                    at: Location {
                        place: place.clone(),
                        path: folder.join(name),
                    },
                    folder: is_folder,
                    include_subfolders: true,
                    mask: String::new(),
                })
            })
            .collect();
        self.add(items, Position::Bottom);
    }

    /// Queues entries of one pane's directory for the other pane's.
    /// Returns whether anything was queued.
    fn enqueue(&mut self, from: PaneId, names: &[Vec<u8>]) -> bool {
        let (Some((source_place, source_path)), Some((target_place, target_path))) =
            (self.place(from), self.place(from.other()))
        else {
            self.fail(
                Some(from.other()),
                "The other pane shows nothing to transfer to.",
            );
            return false;
        };
        let entries = match &self.slot(from).view {
            View::Local { entries, .. } | View::Remote { entries, .. } => entries.clone(),
            View::Empty => Vec::new(),
        };
        let options = |pane: PaneId| {
            self.slots
                .get(pane.index())
                .and_then(|slot| slot.spec.as_ref())
                .map(|spec| spec.options.clone())
        };
        let (source_options, target_options) = (options(from), options(from.other()));
        // The direction says whose case conversion applies.
        let direction = match (&source_place, &target_place) {
            (Place::Site { .. }, Place::Local) => Direction::Download,
            (Place::Local, Place::Site { .. }) => Direction::Upload,
            (Place::Site { .. }, Place::Site { .. }) => Direction::SiteToSite,
            (Place::Local, Place::Local) => Direction::LocalCopy,
        };
        let items: Vec<Item> = names
            .iter()
            .map(|name| {
                let entry = entries.iter().find(|entry| entry.name == *name);
                let converted = target_name(
                    name,
                    direction,
                    source_options.as_ref(),
                    target_options.as_ref(),
                );
                Item::new(Work::Transfer {
                    folder: entry.is_some_and(|entry| entry.kind == EntryKind::Directory),
                    source: Location {
                        place: source_place.clone(),
                        path: source_path.join(name),
                    },
                    target: Location {
                        place: target_place.clone(),
                        path: target_path.join(&converted),
                    },
                    size: entry.and_then(|entry| entry.size),
                    synchronization: Synchronization::OneWay,
                })
            })
            .collect();
        if items.is_empty() {
            return false;
        }
        self.add(items, Position::Bottom);
        true
    }

    fn add(&mut self, items: Vec<Item>, position: Position) {
        if items.is_empty() {
            return;
        }
        let (ids, at) = self.queue.add(items, position);
        let views = ids
            .iter()
            .filter_map(|id| self.queue.get(*id))
            .map(ItemView::of)
            .collect();
        self.events.send(Event::QueueAdded { at, items: views });
        self.unsaved = true;
        self.measure(&ids);
    }

    /// FlashFXP `DirSizeWorker`: has the folders of this computer among
    /// these items weighed, aside, so that the queue can say how much is
    /// left before they are opened.
    fn measure(&self, ids: &[u64]) {
        if !self.settings.transfer.measure_local_folders {
            return;
        }
        let follow_links = self.settings.transfer.follow_symbolic_links;
        for id in ids {
            let Some(Item {
                work:
                    Work::Transfer {
                        folder: true,
                        source:
                            Location {
                                place: Place::Local,
                                path,
                            },
                        ..
                    },
                ..
            }) = self.queue.get(*id)
            else {
                continue;
            };
            let (id, folder, measured) = (*id, runner::local_path(path), self.measured.clone());
            tokio::task::spawn_blocking(move || {
                if let Some(size) = crate::measure::folder_size(&folder, follow_links) {
                    // The engine gone is nobody to tell.
                    let _ = measured.send((id, size));
                }
            });
        }
    }

    fn removed(&mut self, ids: Vec<u64>) {
        if !ids.is_empty() {
            self.events.send(Event::QueueRemoved { ids });
            self.unsaved = true;
        }
    }

    fn waiting_again(&mut self, ids: &[u64]) {
        for id in ids {
            self.events.send(Event::ItemState {
                id: *id,
                state: ItemState::Waiting,
            });
        }
        self.unsaved |= !ids.is_empty();
    }

    fn start(&mut self) {
        self.stop_after_current = false;
        if !self.running {
            self.running = true;
            self.retried_failed = false;
            self.tally = Tally::default();
            self.events.send(Event::QueueRunning(true));
        }
    }

    /// The queue is no longer being worked through.
    fn stopped(&mut self) {
        self.scheduled_run = None;
        self.stop_after_current = false;
        if self.running {
            self.running = false;
            self.events.send(Event::QueueRunning(false));
        }
        for link in self.slots.iter_mut().filter_map(|slot| slot.link.as_mut()) {
            link.forget_listings();
        }
        self.save_if_changed();
        // What the panes show may have changed under them.
        self.backlog.extend([
            Request::Refresh { pane: PaneId::Left },
            Request::Refresh {
                pane: PaneId::Right,
            },
        ]);
    }

    fn abort(&mut self) {
        // Stopped by hand or by its schedule: either way that run is over.
        self.scheduled_run = None;
        if let Some(job) = &self.job {
            job.cancel.notify_one();
        }
        if self.running {
            self.running = false;
            self.events.send(Event::QueueRunning(false));
        }
        self.stop_after_current = false;
    }

    /// Takes the next item off the queue and sets a job to work on it, or
    /// ends the run when nothing is waiting.
    async fn advance(&mut self, requests: &mut UnboundedReceiver<Request>) {
        let id = match self.queue.pick() {
            Next::Item(id) => id,
            Next::BlockedDeletion(id) => {
                return self.give_up(id, "Not deleted: transfers of what it deletes failed");
            }
            Next::Nothing => return self.finished(),
        };
        let Some(item) = self.queue.get(id).cloned() else {
            return;
        };

        // The sites it needs must be connected; a lost connection is made again.
        let places: Vec<Place> = match &item.work {
            Work::Transfer { source, target, .. } => {
                vec![source.place.clone(), target.place.clone()]
            }
            Work::Delete { at, .. } => vec![at.place.clone()],
            Work::Rename { place, .. } | Work::Command { place, .. } => vec![place.clone()],
        };
        for pane in PaneId::BOTH {
            let shows = matches!(
                &self.slot(pane).view,
                View::Remote { key, .. } if places.iter().any(|place| place.key() == Some(key))
            );
            if shows && !self.ensure_link(pane, requests).await {
                return self.give_up(id, "Not connected");
            }
        }
        if !self.running {
            // Stopped while connecting again.
            return;
        }
        self.close_unused(&places).await;

        // The speed limits for this item: the session's if set, else the site's.
        let governing = match item.work.direction() {
            Some(Direction::Download) => places.first(),
            _ => places.last(),
        };
        let site_options = governing
            .and_then(|place| place.key())
            .and_then(|key| {
                self.slots
                    .iter()
                    .filter_map(|slot| slot.link.as_ref())
                    .find(|link| link.key == key)
            })
            .map_or_else(|| self.settings.site.clone(), |link| link.options.clone());
        let shared = Shared {
            settings: self.settings.clone(),
            mode: self.mode,
            download: Limiter::from_kilobytes(
                self.limits
                    .download
                    .unwrap_or(site_options.download_limit_kbps),
            ),
            upload: Limiter::from_kilobytes(
                self.limits.upload.unwrap_or(site_options.upload_limit_kbps),
            ),
        };

        self.queue.start(id);
        self.unsaved = true;
        self.events.send(Event::ItemState {
            id,
            state: ItemState::Active,
        });
        let Some(item) = self.queue.get(id).cloned() else {
            return;
        };

        let mut links = [
            self.slot(PaneId::Left).link.take(),
            self.slot(PaneId::Right).link.take(),
        ];
        let events = self.events.clone();
        let cancel = Arc::new(Notify::new());
        let cancelled = cancel.clone();
        let (answers, mut incoming) = unbounded_channel();
        let handle = tokio::spawn(async move {
            let outcome = {
                let mut ends = Ends { links: &mut links };
                let mut report = Report {
                    id,
                    events: &events,
                    answers: &mut incoming,
                };
                tokio::select! {
                    outcome = runner::run(&item, &mut ends, &shared, &mut report) => Some(outcome),
                    () = cancelled.notified() => None,
                }
            };
            if outcome.is_none() {
                runner::settle(&mut links).await;
            }
            JobEnd { links, outcome }
        });
        self.job = Some(Job {
            id,
            handle,
            cancel,
            answers,
        });
    }

    /// FlashFXP "Close unused server connections during transfer": a pane
    /// whose site the item about to be worked on has nothing to do with
    /// lets go of its connection. It is made again when the pane is next used.
    async fn close_unused(&mut self, places: &[Place]) {
        if !self.settings.transfer.close_unused_connections {
            return;
        }
        for pane in PaneId::BOTH {
            let unused = matches!(
                &self.slot(pane).view,
                View::Remote { key, .. } if !places.iter().any(|place| place.key() == Some(key))
            );
            if unused && let Some(link) = self.slot(pane).link.take() {
                self.events.log(
                    Some(pane),
                    LogKind::Note,
                    format!(
                        "Closing the connection to {}: not used by this transfer",
                        link.name
                    ),
                );
                link.quit().await;
            }
        }
    }

    fn give_up(&mut self, id: u64, reason: &str) {
        let remove = self.settings.transfer.remove_failed_from_queue;
        self.queue.fail(id, reason, remove);
        self.tally.failed += 1;
        self.unsaved = true;
        self.events.log(None, LogKind::Error, reason);
        self.events.send(Event::ItemState {
            id,
            state: ItemState::Failed(reason.to_owned()),
        });
        if remove {
            self.events.send(Event::QueueRemoved { ids: vec![id] });
        }
    }

    /// FlashFXP "Folder Cache: Refresh on file transfer": a pane that shows
    /// the folder a file just arrived in lists it again at once, if the
    /// site's options say so. Otherwise the pane changes when it is next
    /// refreshed, which the end of the queue does.
    async fn show_arrival(&mut self, target: &Location, requests: &mut UnboundedReceiver<Request>) {
        let folder = runner::parent_of(&target.path);
        let shown = PaneId::BOTH.into_iter().find(|pane| {
            self.slots.get(pane.index()).is_some_and(|slot| {
                let there = matches!(&slot.view, View::Remote { key, path, .. }
                    if Some(key.as_str()) == target.place.key() && path == folder.as_bytes());
                let wanted = slot
                    .link
                    .as_ref()
                    .is_some_and(|link| link.options.cache_refresh_on_transfer && !link.broken);
                there && wanted
            })
        });
        if let Some(pane) = shown {
            self.refresh(pane, requests).await;
        }
    }

    /// FlashFXP "Remove empty folder on upload failure": the folder an
    /// upload that was given up on was going to is removed if nothing is in
    /// it. Not while other items of the queue are still going there, and
    /// never the top of the site.
    async fn remove_folder_left_empty(&mut self, target: &Location) {
        let folder = runner::parent_of(&target.path);
        if folder.as_bytes().len() <= 1 {
            return;
        }
        let awaited = self.queue.items().iter().any(|item| {
            matches!(item.state, State::Waiting | State::Active)
                && matches!(&item.work, Work::Transfer { target: other, .. }
                    if other.place.same_as(&target.place)
                        && other.path.as_bytes().starts_with(folder.as_bytes()))
        });
        if awaited {
            return;
        }
        let key = target.place.key().map(str::to_owned);
        let events = self.events.clone();
        let link = self
            .slots
            .iter_mut()
            .filter_map(|slot| slot.link.as_mut())
            .find(|link| Some(link.key.as_str()) == key.as_deref() && !link.broken);
        let Some(link) = link else {
            return;
        };
        link.forget(folder.as_bytes());
        let empty =
            matches!(link.listing(folder.as_bytes()).await, Ok(entries) if entries.is_empty());
        if empty && link.rmdir(folder.as_bytes()).await.is_ok() {
            link.forget(folder.as_bytes());
            events.log(
                None,
                LogKind::Note,
                format!("{folder}: removed, nothing was uploaded into it"),
            );
        }
    }

    /// Removes from the queue what a site said it already has: the other
    /// files of the same folder named in its refusal.
    fn drop_dupes(&mut self, id: u64, item: Option<&Item>, dupes: &[String]) {
        let Some(Work::Transfer { target, .. }) = item.map(|item| &item.work) else {
            return;
        };
        if dupes.is_empty() {
            return;
        }
        let split = |path: &Name| {
            let text = path.lossy();
            match text.rsplit_once('/') {
                Some((folder, name)) => (folder.to_owned(), name.to_owned()),
                None => (String::new(), text),
            }
        };
        let (folder, _) = split(&target.path);
        let found: Vec<(u64, String)> = self
            .queue
            .items()
            .iter()
            .filter(|other| other.id != id && other.state == State::Waiting)
            .filter_map(|other| match &other.work {
                Work::Transfer { target: there, .. } if there.place.same_as(&target.place) => {
                    let (parent, name) = split(&there.path);
                    (parent == folder && dupes.contains(&name)).then_some((other.id, name))
                }
                _ => None,
            })
            .collect();
        for (_, name) in &found {
            self.events.log(
                None,
                LogKind::Note,
                format!("{name} is already there: removed from the queue"),
            );
        }
        let ids: Vec<u64> = found.into_iter().map(|(id, _)| id).collect();
        let removed = self.queue.remove(&ids);
        self.removed(removed);
    }

    #[expect(clippy::too_many_lines, reason = "one arm per way an item can end")]
    fn job_ended(&mut self, (id, end): (u64, Option<JobEnd>)) {
        self.job = None;
        let (links, outcome) = match end {
            Some(end) => (end.links, end.outcome),
            // The job itself fell over: its connections went with it.
            None => (
                [None, None],
                Some(Outcome::Failed(runner::Failure {
                    reason: "The transfer stopped unexpectedly".to_owned(),
                    retry: true,
                    dupes: Vec::new(),
                })),
            ),
        };
        for (pane, link) in PaneId::BOTH.into_iter().zip(links) {
            let events = self.events.clone();
            let slot = self.slot(pane);
            slot.used = Some(Instant::now());
            slot.idle_since = None;
            match link {
                Some(link) if link.broken => {
                    events.log(
                        Some(pane),
                        LogKind::Error,
                        format!("The connection to {} was lost", link.name),
                    );
                    events.send(Event::ConnectionLost { pane });
                }
                link => slot.link = link,
            }
        }
        self.unsaved = true;

        let item = self.queue.get(id).cloned();
        let label = item.as_ref().map_or_default(|item| item.work.label());
        match outcome {
            None => {
                // Aborted: the item waits again.
                self.queue.retry(id, false);
                self.events
                    .log(None, LogKind::Note, format!("{label}: aborted"));
                self.events.send(Event::ItemState {
                    id,
                    state: ItemState::Waiting,
                });
            }
            Some(Outcome::Done(_)) => {
                self.queue.finish(id);
                self.tally.done += 1;
                self.events.send(Event::ItemState {
                    id,
                    state: ItemState::Done,
                });
                if let Some(Work::Transfer {
                    folder: false,
                    target,
                    ..
                }) = item.as_ref().map(|item| &item.work)
                    && matches!(target.place, Place::Site { .. })
                {
                    self.arrived = Some(target.clone());
                }
            }
            Some(Outcome::Skipped(skipped)) => {
                self.queue.finish(id);
                self.tally.skipped += 1;
                self.events.log(
                    None,
                    LogKind::Note,
                    format!("{label}: skipped, {}", skipped.reason()),
                );
                self.events.send(Event::ItemState {
                    id,
                    state: ItemState::Skipped(skipped.reason().to_owned()),
                });
            }
            Some(Outcome::Expanded(children)) => {
                let (ids, at) = self.queue.expand(id, children);
                let views = ids
                    .iter()
                    .filter_map(|id| self.queue.get(*id))
                    .map(ItemView::of)
                    .collect();
                self.events.send(Event::ItemState {
                    id,
                    state: ItemState::Done,
                });
                self.events.send(Event::QueueAdded { at, items: views });
            }
            Some(Outcome::Failed(failure)) => {
                self.drop_dupes(id, item.as_ref(), &failure.dupes);
                let allowed = item
                    .as_ref()
                    .and_then(|item| item.work.direction())
                    .map_or(0, |direction| retries(direction, &self.settings.transfer));
                let attempts = item.as_ref().map_or(1, |item| item.attempts);
                if failure.retry && attempts <= allowed {
                    self.events.log(
                        None,
                        LogKind::Error,
                        format!(
                            "{label}: {} (attempt {attempts} of {})",
                            failure.reason,
                            allowed + 1
                        ),
                    );
                    let at_bottom = self.settings.transfer.retry_at_bottom;
                    self.queue.retry(id, at_bottom);
                    self.events.send(Event::ItemState {
                        id,
                        state: ItemState::Waiting,
                    });
                    if at_bottom {
                        self.events.send(Event::QueueOrder {
                            ids: self.queue.order(),
                        });
                    }
                } else {
                    self.give_up(id, &format!("{label}: {}", failure.reason));
                    // FlashFXP "Remove empty folder on upload failure".
                    if self.settings.transfer.remove_empty_folder_on_failure
                        && let Some(Work::Transfer {
                            folder: false,
                            target,
                            ..
                        }) = item.as_ref().map(|item| &item.work)
                        && matches!(target.place, Place::Site { .. })
                    {
                        self.given_up_upload = Some(target.clone());
                    }
                }
            }
        }

        if self.stop_after_current {
            self.stopped();
        }
        if !self.deferred.is_empty() {
            self.backlog.extend(self.deferred.drain(..));
        }
        if !self.running {
            self.save_if_changed();
        }
    }

    /// Nothing is waiting any more.
    fn finished(&mut self) {
        // FlashFXP "Reset and retry failed transfers", once per run.
        if self.settings.transfer.retry_failed_before_completing && !self.retried_failed {
            self.retried_failed = true;
            let again = self.queue.reset_all_failed();
            if !again.is_empty() {
                self.tally.failed = self.tally.failed.saturating_sub(again.len());
                self.waiting_again(&again);
                return;
            }
        }
        let tally = self.tally;
        // A scheduled run may end in its own way.
        let action = self
            .scheduled_run
            .take()
            .and_then(|(_, action)| action)
            .unwrap_or(self.settings.transfer.on_complete);
        self.stopped();
        self.events.log(
            None,
            LogKind::Note,
            format!(
                "Queue completed: {} done, {} failed, {} skipped",
                tally.done, tally.failed, tally.skipped
            ),
        );
        if action == OnComplete::Disconnect {
            for pane in PaneId::BOTH {
                if self.shows_site(pane) {
                    self.backlog.push_back(Request::Disconnect { pane });
                }
            }
        }
        self.events.send(Event::QueueFinished {
            action,
            done: tally.done,
            failed: tally.failed,
            skipped: tally.skipped,
        });
    }

    /// FlashFXP "Schedule At..": starts the queue when the moment of the
    /// schedule has come, and stops a scheduled run whose time is up. Then
    /// what was to happen at the end of that run happens anyway.
    fn follow_schedule(&mut self, now: u64) {
        if let Some(schedule) = self.schedule.take_if(|schedule| schedule.start <= now) {
            self.events.send(Event::Scheduled(None));
            let waiting = self
                .queue
                .items()
                .iter()
                .any(|item| matches!(item.state, State::Waiting));
            if self.running {
                self.events.log(
                    None,
                    LogKind::Note,
                    "Scheduled start: the queue is running already",
                );
            } else if waiting {
                self.events
                    .log(None, LogKind::Note, "Scheduled start of the queue");
                self.events.send(Event::ScheduleStarted);
                self.start();
                self.scheduled_run = Some((schedule.stop_by, schedule.on_complete));
            } else {
                self.events.log(
                    None,
                    LogKind::Note,
                    "Scheduled start: nothing in the queue is waiting",
                );
            }
        }
        let Some((Some(end), action)) = self.scheduled_run else {
            return;
        };
        if now < end || !self.running {
            return;
        }
        let action = action.unwrap_or(self.settings.transfer.on_complete);
        let tally = self.tally;
        self.events.log(
            None,
            LogKind::Error,
            "Scheduled stop: the queue was not completed in time",
        );
        self.abort();
        self.events.send(Event::ScheduleStopped);
        if action == OnComplete::Disconnect {
            for pane in PaneId::BOTH {
                if self.shows_site(pane) {
                    self.backlog.push_back(Request::Disconnect { pane });
                }
            }
        }
        self.events.send(Event::QueueFinished {
            action,
            done: tally.done,
            failed: tally.failed,
            skipped: tally.skipped,
        });
    }

    /// Writes the queue to its file if it changed since the last time.
    fn save_if_changed(&mut self) {
        if !self.unsaved {
            return;
        }
        self.unsaved = false;
        let Some(path) = &self.autosave else {
            return;
        };
        if !self.settings.general.autosave_queue_on_change {
            return;
        }
        let saved = write_queue(&self.queue, path);
        if let Err(message) = saved {
            self.events.log(
                None,
                LogKind::Error,
                format!("The queue could not be saved: {message}"),
            );
        }
    }
}

/// Writes a queue to a file: beside it first and renamed over, so that a
/// crash never leaves half a file.
fn write_queue(queue: &Queue, path: &Path) -> Result<(), String> {
    let text = queue.to_toml(None).map_err(|error| error.to_string())?;
    let io = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, text)
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(io)
}

/// Something a pane is asked to do at once about the files it shows.
enum Operation {
    Delete(Vec<Vec<u8>>),
    Rename { from: Vec<u8>, to: Vec<u8> },
    MakeFolder(Vec<u8>),
}

/// Why a connection was not made.
enum Refusal {
    /// The certificate is not trusted.
    Certificate {
        host: String,
        fingerprint: Fingerprint,
        reason: String,
    },
    /// The SSH host key is not one accepted for the site.
    HostKey {
        host: String,
        algorithm: String,
        fingerprint: String,
        changed: bool,
    },
    /// The site has only encryption the default TLS backend refuses.
    Outdated { host: String, reason: String },
    /// Asked to stop trying.
    Stopped,
    /// Anything else.
    Failed(String),
}

/// What to say about a host key that was not accepted.
fn host_key_message(host: &str, algorithm: &str, fingerprint: &str, changed: bool) -> String {
    if changed {
        format!(
            "THE HOST KEY OF {host} HAS CHANGED. It is now {algorithm} {fingerprint}, which is \
             not the key accepted before. Someone may be intercepting the connection: nothing \
             was sent. If the site really changed its key, remove the old one from the site's \
             trusted host keys and connect again."
        )
    } else {
        format!("The host key of {host} is not known yet: {algorithm} {fingerprint}")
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

#[cfg(test)]
mod tests {
    use super::*;
    use lightfxp_proto::ReplyParser;

    fn rejected(line: &[u8]) -> FtpError {
        let reply = ReplyParser::new().push_line(line).unwrap().unwrap();
        FtpError::rejected("USER someone", &reply)
    }

    #[test]
    fn the_login_limit_of_glftpd_is_told_from_other_refusals() {
        // As glftpd 2.17 says it, recorded in the lab.
        assert!(is_login_limit(&rejected(
            b"530 Sorry, your account is restricted to 1 simultaneous logins."
        )));
        assert!(!is_login_limit(&rejected(b"530 Login incorrect.")));
        assert!(!is_login_limit(&rejected(
            b"421 Too many simultaneous logins, try later"
        )));
        assert!(!is_login_limit(&FtpError::Closed));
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

    #[test]
    fn what_the_interface_is_shown_of_each_kind_of_item() {
        let site = Place::Site {
            key: "k".to_owned(),
            name: "My site".to_owned(),
        };
        let at = |place: &Place, path: &str| Location {
            place: place.clone(),
            path: Name::from(path),
        };
        let view = |work| ItemView::of(&Item::new(work));

        let download = view(Work::Transfer {
            folder: false,
            source: at(&site, "/pub/file.bin"),
            target: at(&Place::Local, "/home/me/file.bin"),
            size: Some(42),
            synchronization: Synchronization::OneWay,
        });
        assert_eq!(download.name, "file.bin");
        assert_eq!(download.kind, TransferKind::Download);
        assert_eq!(
            (download.source.as_str(), download.target.as_str()),
            ("My site", "/home/me/file.bin")
        );
        assert_eq!(download.size, Some(42));
        assert_eq!(download.state, ItemState::Waiting);

        let folder = view(Work::Transfer {
            folder: true,
            source: at(&Place::Local, "/home/me/dir"),
            target: at(&site, "/pub/dir"),
            size: None,
            synchronization: Synchronization::OneWay,
        });
        assert!(folder.folder);
        assert_eq!(folder.kind, TransferKind::Upload);

        let deletion = view(Work::Delete {
            at: at(&site, "/pub/old"),
            folder: true,
            include_subfolders: true,
            mask: String::new(),
        });
        assert_eq!(
            (deletion.kind, deletion.name.as_str()),
            (TransferKind::Action, "old")
        );

        let command = view(Work::Command {
            place: site.clone(),
            line: "SITE WHO".to_owned(),
        });
        assert_eq!(
            (command.kind, command.name.as_str(), command.source.as_str()),
            (TransferKind::Action, "SITE WHO", "My site")
        );

        let mut failed = Item::new(Work::Rename {
            place: site,
            from: Name::from("/a"),
            to: Name::from("/b"),
        });
        failed.state = State::Failed("no".to_owned());
        assert_eq!(
            ItemView::of(&failed).state,
            ItemState::Failed("no".to_owned())
        );
    }
}
