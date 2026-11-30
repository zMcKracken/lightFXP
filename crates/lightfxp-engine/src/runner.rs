// SPDX-License-Identifier: GPL-3.0-or-later

//! Carries out one item of the queue.
//!
//! The queue says what to do and the decisions say how; this module does it:
//! it gathers what is known about the two files, asks [`crate::decide`],
//! moves the bytes, and reports what happened. It never touches the queue
//! itself: the outcome goes back to the service, which owns it.

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lightfxp_config::choices::SiteToSiteMethod;
use lightfxp_config::choices::{CaseConversion, TransferMode};
use lightfxp_config::rules::{RuleAction, SelectiveSet, SkipCandidate, TransferRules};
use lightfxp_config::{Settings, SiteOptions};
use lightfxp_ftp::FtpError;
use lightfxp_proto::xdupe::dupe_names_in_text;
use lightfxp_proto::{Entry, EntryKind, Precision};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::ascii;
use crate::decide::{
    self, Candidate, Facts, Resuming, SkipPolicy, Skipped, Verdict, action_for, can_resume,
    convert_case, deletion_matches, existing, is_ascii, set_aside_name, skip_before_transfer,
};
use crate::fxp::{self, FxpError, FxpOptions, Side, Unprotectable};
use crate::limit::{Limiter, Throttled, is_local_network};
pub use crate::link::Link;
use crate::link::LinkError;
use crate::queue::{Direction, Item, Location, Name, Place, Synchronization, Work, order_children};
use crate::service::{Event, Events, LogKind};

/// The two connections a job may use: what the two panes are connected to.
pub struct Ends<'a> {
    /// The connections, absent where a pane shows something else.
    pub links: &'a mut [Option<Link>; 2],
}

impl Ends<'_> {
    fn site(&mut self, place: &Place) -> Result<&mut Link, Failure> {
        let Place::Site { key, name } = place else {
            return Err(Failure::fatal("not a site"));
        };
        self.links
            .iter_mut()
            .flatten()
            .find(|link| link.key == *key)
            .ok_or_else(|| Failure::fatal(&format!("not connected to {name}")))
    }

    /// The connections for a transfer from one site to another. Two panes
    /// connected to the same site give a transfer within that site.
    fn pair(&mut self, source: &Place, target: &Place) -> Result<(&mut Link, &mut Link), Failure> {
        let (
            Place::Site {
                key: from,
                name: from_name,
            },
            Place::Site {
                key: to,
                name: to_name,
            },
        ) = (source, target)
        else {
            return Err(Failure::fatal("not two sites"));
        };
        // Which way round the two connections are is settled before either
        // is borrowed for good.
        let key_at = |index: usize| {
            self.links
                .get(index)
                .and_then(Option::as_ref)
                .map(|link| link.key.as_str())
        };
        let straight = key_at(0) == Some(from.as_str()) && key_at(1) == Some(to.as_str());
        let crossed = key_at(1) == Some(from.as_str()) && key_at(0) == Some(to.as_str());
        let [first, second] = &mut *self.links;
        match (first, second) {
            (Some(a), Some(b)) if straight || crossed => Ok(if straight { (a, b) } else { (b, a) }),
            _ => Err(Failure::fatal(&format!(
                "a transfer from {from_name} to {to_name} needs both connected"
            ))),
        }
    }
}

/// What every job is given.
#[derive(Clone)]
pub struct Shared {
    /// The preferences.
    pub settings: Arc<Settings>,
    /// The session's transfer mode.
    pub mode: TransferMode,
    /// The download speed limit.
    pub download: Limiter,
    /// The upload speed limit.
    pub upload: Limiter,
}

impl Shared {
    fn selective(&self, name: &str) -> Option<&SelectiveSet> {
        self.settings
            .filters
            .selective
            .iter()
            .find(|set| set.name == name && !name.is_empty())
    }
}

/// What a person answers when asked about a file that already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Replace it.
    Overwrite,
    /// Continue it.
    Resume,
    /// Leave it.
    Skip,
    /// Set it aside under another name and transfer.
    Rename,
}

/// How a job reports and asks.
pub struct Report<'a> {
    /// The queue item being worked on.
    pub id: u64,
    /// Where events go.
    pub events: &'a Events,
    /// Where answers to questions arrive.
    pub answers: &'a mut UnboundedReceiver<Answer>,
}

impl Report<'_> {
    fn note(&self, text: String) {
        self.events.log(None, LogKind::Note, text);
    }
}

/// Why an item could not be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// What happened.
    pub reason: String,
    /// Whether trying again could end differently.
    pub retry: bool,
    /// Names the server says it already has (glftpd's X-DUPE), found in the
    /// refusal: they need not be tried at all.
    pub dupes: Vec<String>,
}

impl Failure {
    fn fatal(reason: &str) -> Self {
        Self {
            reason: reason.to_owned(),
            retry: false,
            dupes: Vec::new(),
        }
    }

    fn again(reason: String) -> Self {
        Self {
            reason,
            retry: true,
            dupes: Vec::new(),
        }
    }

    fn of_local(path: &std::path::Path, error: &std::io::Error) -> Self {
        Self::fatal(&format!("{}: {error}", path.display()))
    }
}

/// How a job ended.
#[derive(Debug)]
pub enum Outcome {
    /// Done, with the bytes moved.
    Done(u64),
    /// Left alone, and why.
    Skipped(Skipped),
    /// It was a folder: these are its contents, to take its place.
    Expanded(Vec<Item>),
    /// It could not be done.
    Failed(Failure),
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// A path on this computer from the bytes of a queue item.
#[must_use]
pub fn local_path(path: &Name) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        PathBuf::from(std::ffi::OsStr::from_bytes(path.as_bytes()))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(path.lossy())
    }
}

pub(crate) fn parent_of(path: &Name) -> Name {
    let bytes = path
        .as_bytes()
        .strip_suffix(b"/")
        .unwrap_or(path.as_bytes());
    match bytes.iter().rposition(|byte| *byte == b'/') {
        Some(0) => Name::from("/"),
        Some(slash) => Name(bytes.get(..slash).unwrap_or(b"/").to_vec()),
        None => Name::default(),
    }
}

fn local_facts(path: &std::path::Path) -> Option<Facts> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .map(|seconds| (seconds, Precision::Seconds));
    Some(Facts {
        size: metadata.is_file().then_some(metadata.len()),
        modified,
    })
}

/// The transfer rules in force: the site's own when it has any, otherwise
/// the global ones.
fn rules_for<'a>(settings: &'a Settings, site: Option<&'a SiteOptions>) -> &'a TransferRules {
    match site {
        Some(options) if options.transfer_rules != TransferRules::default() => {
            &options.transfer_rules
        }
        _ => &settings.rules,
    }
}

/// What a site's error means for the item. What it means for the connection
/// the link has noted already.
fn site_failure(link: &Link, error: &LinkError) -> Failure {
    Failure {
        reason: format!("{}: {error}", link.name),
        retry: error.worth_retrying(),
        dupes: error.dupes(),
    }
}

/// Whether an FTP error leaves the control connection unusable.
const fn ftp_breaks(error: &FtpError) -> bool {
    matches!(
        error,
        FtpError::Io(_) | FtpError::Closed | FtpError::Timeout { .. } | FtpError::InvalidReply(_)
    )
}

fn fxp_failure(source: &mut Link, target: &mut Link, error: &FxpError) -> Failure {
    let mut dupes = Vec::new();
    let retry = match error {
        FxpError::Server { side, error, .. } => {
            let link = if *side == Side::Source {
                source
            } else {
                target
            };
            if ftp_breaks(error) {
                link.broken = true;
            }
            if let FtpError::Rejected { text, .. } = error {
                dupes = dupe_names_in_text(text);
            }
            !matches!(error, FtpError::Rejected { code, .. } if *code >= 500)
        }
        FxpError::Refused { reply, .. } => {
            dupes = dupe_names_in_text(&reply.text_lossy());
            reply.code().get() < 500
        }
        FxpError::NoSecureMethod | FxpError::NotSecure(_) => false,
        _ => true,
    };
    Failure {
        reason: error.to_string(),
        retry,
        dupes,
    }
}

/// Carries out one item.
pub async fn run(
    item: &Item,
    ends: &mut Ends<'_>,
    shared: &Shared,
    report: &mut Report<'_>,
) -> Outcome {
    let result = match &item.work {
        Work::Transfer {
            folder: true,
            source,
            target,
            synchronization,
            ..
        } => folder(item, source, target, *synchronization, ends, shared).await,
        Work::Transfer {
            source,
            target,
            size,
            ..
        } => {
            let outcome = file(item, source, target, *size, ends, shared, report).await;
            if matches!(outcome, Ok(Outcome::Done(_))) {
                // The folder it went to is not what a pane remembers of it.
                if let Ok(link) = ends.site(&target.place) {
                    link.arrived(target.path.as_bytes());
                }
                run_after(source, target, shared, report);
            }
            outcome
        }
        Work::Delete {
            at,
            folder,
            include_subfolders,
            mask,
        } => delete(at, *folder, *include_subfolders, mask, ends)
            .await
            .map(|()| Outcome::Done(0)),
        Work::Rename { place, from, to } => rename(place, from, to, ends)
            .await
            .map(|()| Outcome::Done(0)),
        Work::Command { place, line } => command(place, line, ends, shared)
            .await
            .map(|()| Outcome::Done(0)),
    };
    result.unwrap_or_else(Outcome::Failed)
}

/// FlashFXP `DiskBuffer`, in bytes: between 32 and 2048 KB, whatever is
/// written in the preferences.
#[must_use]
pub fn disk_buffer_bytes(kilobytes: u32) -> usize {
    kilobytes.clamp(32, 2048) as usize * 1024
}

/// FlashFXP `[run]`: starts the program the preferences name after a file
/// has been transferred, and does not wait for it. `%f` in its arguments
/// is the file: where it is on this computer if either end is here, its
/// path on the receiving site otherwise.
fn run_after(source: &Location, target: &Location, shared: &Shared, report: &Report<'_>) {
    let transfer = &shared.settings.transfer;
    let program = transfer.run_after_transfer.trim();
    if program.is_empty() {
        return;
    }
    let file = match (&source.place, &target.place) {
        (_, Place::Local) => local_path(&target.path).display().to_string(),
        (Place::Local, _) => local_path(&source.path).display().to_string(),
        _ => target.path.lossy(),
    };
    let started = std::process::Command::new(program)
        .args(arguments(&transfer.run_after_transfer_arguments, &file))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match started {
        // Waited for elsewhere, so that it does not linger once it ends.
        Ok(mut child) => drop(tokio::task::spawn_blocking(move || child.wait())),
        Err(error) => report.note(format!("{program} could not be started: {error}")),
    }
}

/// Splits the arguments of the program to run: at spaces, except within
/// double quotes. `%f` becomes the file afterwards, so that a name with
/// spaces in it stays one argument.
#[must_use]
pub fn arguments(text: &str, file: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut started) = (false, false);
    for character in text.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            space if space.is_whitespace() && !quoted => {
                if started {
                    found.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started {
        found.push(current);
    }
    found
        .into_iter()
        .map(|argument| argument.replace("%f", file))
        .collect()
}

/// The site whose options govern a transfer: the remote end, and for a
/// transfer between sites the one receiving.
fn governing<'a>(
    direction: Direction,
    source: Option<&'a SiteOptions>,
    target: Option<&'a SiteOptions>,
) -> Option<&'a SiteOptions> {
    match direction {
        Direction::Download => source,
        Direction::Upload | Direction::SiteToSite => target,
        Direction::LocalCopy => None,
    }
}

fn case_conversion(direction: Direction, options: Option<&SiteOptions>) -> CaseConversion {
    options.map_or(CaseConversion::None, |options| match direction {
        Direction::Download | Direction::LocalCopy => options.case_conversion_download,
        Direction::Upload => options.case_conversion_upload,
        Direction::SiteToSite => options.case_conversion_site_to_site,
    })
}

/// The name a file or folder gets at the destination.
#[must_use]
pub fn target_name(
    name: &[u8],
    direction: Direction,
    source: Option<&SiteOptions>,
    target: Option<&SiteOptions>,
) -> Vec<u8> {
    let conversion = case_conversion(direction, governing(direction, source, target));
    match (conversion, std::str::from_utf8(name)) {
        (CaseConversion::None, _) | (_, Err(_)) => name.to_vec(),
        (conversion, Ok(text)) => convert_case(text, conversion).into_bytes(),
    }
}

fn options_at(ends: &Ends<'_>, place: &Place) -> Option<SiteOptions> {
    let key = place.key()?;
    ends.links
        .iter()
        .flatten()
        .find(|link| link.key == key)
        .map(|link| link.options.clone())
}

fn skip_check(
    item: &Item,
    source: &Location,
    is_folder: bool,
    size: Option<u64>,
    options: [Option<&SiteOptions>; 2],
    shared: &Shared,
) -> Option<Skipped> {
    let name = String::from_utf8_lossy(source.path.file_name()).into_owned();
    let path = source.path.lossy();
    let site_entries: Vec<_> = options
        .iter()
        .flatten()
        .flat_map(|options| options.skiplist.iter().cloned())
        .collect();
    skip_before_transfer(
        Candidate {
            item: SkipCandidate {
                name: &name,
                path: &path,
                is_folder,
            },
            size,
            manual: item.manual,
            hidden_local: source.place == Place::Local && name.starts_with('.'),
        },
        SkipPolicy {
            filters: &shared.settings.filters,
            site_uses_skiplist: options.iter().flatten().all(|options| options.use_skiplist),
            site_skiplist: &site_entries,
            selective: shared.selective(&item.selective),
            show_hidden_local: shared.settings.file_browser.show_hidden_local,
        },
    )
}

/// Whether the rules look at dates at all: only then is it worth asking a
/// server for one.
fn rules_need_dates(rules: &TransferRules) -> bool {
    rules
        .rules
        .iter()
        .any(|rule| rule.date != lightfxp_config::rules::DateTest::Any)
}

#[expect(clippy::too_many_lines, reason = "the life of one file, in order")]
async fn file(
    item: &Item,
    source: &Location,
    target: &Location,
    size: Option<u64>,
    ends: &mut Ends<'_>,
    shared: &Shared,
    report: &mut Report<'_>,
) -> Result<Outcome, Failure> {
    let direction = item
        .work
        .direction()
        .ok_or_else(|| Failure::fatal("not a transfer"))?;
    let source_options = options_at(ends, &source.place);
    let target_options = options_at(ends, &target.place);
    let governing = governing(direction, source_options.as_ref(), target_options.as_ref()).cloned();
    let settings = &shared.settings;

    if let Some(skipped) = skip_check(
        item,
        source,
        false,
        size,
        [source_options.as_ref(), target_options.as_ref()],
        shared,
    ) {
        return Ok(Outcome::Skipped(skipped));
    }

    let rules = rules_for(settings, governing.as_ref()).clone();
    let fresh = rules.request_size_and_date;
    let name = String::from_utf8_lossy(source.path.file_name()).into_owned();
    let ascii = is_ascii(&name, shared.mode, &settings.filters.ascii);

    // What is known about the source.
    let mut source_facts = match &source.place {
        Place::Local => local_facts(&local_path(&source.path))
            .ok_or_else(|| Failure::fatal(&format!("{} is no longer there", source.path)))?,
        Place::Site { .. } => {
            let link = ends.site(&source.place)?;
            let known = if fresh {
                link.facts(&source.path, true)
                    .await
                    .map_err(|error| site_failure(link, &error))?
            } else {
                None
            };
            known.unwrap_or(Facts {
                size,
                modified: None,
            })
        }
    };
    if source_facts.size.is_none() {
        source_facts.size = size;
    }

    // What is at the destination already.
    let target_facts = match &target.place {
        Place::Local => local_facts(&local_path(&target.path)),
        Place::Site { .. } => {
            let link = ends.site(&target.place)?;
            link.facts(&target.path, fresh)
                .await
                .map_err(|error| site_failure(link, &error))?
        }
    };

    // The source's date is only fetched when something will look at it.
    let preserve = match direction {
        Direction::Download | Direction::LocalCopy => rules.preserve_date_download,
        Direction::Upload => rules.preserve_date_upload,
        Direction::SiteToSite => rules.preserve_date_site_to_site,
    };
    let wanted = preserve || (target_facts.is_some() && rules_need_dates(&rules));
    if source_facts.modified.is_none() && wanted && source.place != Place::Local {
        let link = ends.site(&source.place)?;
        let from_listing = link
            .facts(&source.path, false)
            .await
            .ok()
            .flatten()
            .and_then(|facts| facts.modified);
        source_facts.modified = match from_listing {
            Some(exact @ (_, Precision::Seconds)) => Some(exact),
            vaguer => link.exact_date(source.path.as_bytes()).await.or(vaguer),
        };
    }

    // Decide.
    let features_allow = |options: &Option<SiteOptions>, ends: &Ends<'_>, place: &Place| {
        let Some(options) = options else {
            return true;
        };
        let server_says = place.key().is_none_or(|key| {
            ends.links
                .iter()
                .flatten()
                .find(|link| link.key == key)
                .is_none_or(Link::can_restart)
        });
        can_resume(options.resume_support, server_says)
    };
    let resuming = Resuming {
        possible: direction != Direction::LocalCopy
            && features_allow(&source_options, ends, &source.place)
            && features_allow(&target_options, ends, &target.place),
        binary: !ascii,
        binary_only: rules.resume_binary_only,
        rollback: if direction == Direction::Download {
            u64::from(rules.rollback_kb) * 1024
        } else {
            0
        },
    };
    let compared = target_facts
        .as_ref()
        .map(|target| existing(&source_facts, target, direction));
    let action = compared.map_or(RuleAction::Overwrite, |existing| {
        action_for(&rules, existing, item.attempts > 1)
    });
    let mut decided = decide::verdict(action, &source_facts, target_facts.as_ref(), resuming);
    if decided == Verdict::Ask {
        let answer = ask(
            report,
            item,
            source_facts,
            target_facts.unwrap_or_default(),
            rules.ask_timeout_seconds,
        )
        .await;
        decided = match answer {
            Answer::Skip => Verdict::Skip(Skipped::Declined),
            Answer::Overwrite => decide::verdict(
                RuleAction::Overwrite,
                &source_facts,
                target_facts.as_ref(),
                resuming,
            ),
            Answer::Resume => decide::verdict(
                RuleAction::Resume,
                &source_facts,
                target_facts.as_ref(),
                resuming,
            ),
            Answer::Rename => decide::verdict(
                RuleAction::Rename,
                &source_facts,
                target_facts.as_ref(),
                resuming,
            ),
        };
    }
    let (offset, set_aside) = match decided {
        Verdict::Skip(skipped) => return Ok(Outcome::Skipped(skipped)),
        Verdict::Transfer { offset, set_aside } => (offset, set_aside),
        // Asked and answered above.
        Verdict::Ask => (0, false),
    };

    if set_aside {
        let old = String::from_utf8_lossy(target.path.file_name()).into_owned();
        let aside = parent_of(&target.path).join(set_aside_name(&old, now_unix()).as_bytes());
        report.note(format!("{} is kept as {}", target.path, aside));
        rename(&target.place, &target.path, &aside, ends).await?;
    }

    // Move the bytes. A site that refuses text transfers, as glftpd does,
    // is sent the file again as it is: FlashFXP's "smart mode".
    let refuses_text = |ends: &Ends<'_>| {
        [&source.place, &target.place]
            .into_iter()
            .filter_map(Place::key)
            .any(|key| {
                ends.links
                    .iter()
                    .flatten()
                    .any(|link| link.key == key && link.binary_only)
            })
    };
    let compressing = |ends: &Ends<'_>| {
        [&source.place, &target.place]
            .into_iter()
            .filter_map(Place::key)
            .any(|key| {
                ends.links
                    .iter()
                    .flatten()
                    .any(|link| link.key == key && link.is_compressed())
            })
    };
    let mut ascii = ascii && !refuses_text(ends);
    let moved = loop {
        let movement = Movement {
            direction,
            source,
            target,
            offset,
            ascii,
            total: source_facts.size,
        };
        match move_bytes(movement, ends, shared, report).await {
            Err(failure)
                if ascii
                    && settings.transfer.smart_mode
                    && failure.reason.to_ascii_lowercase().contains("ascii") =>
            {
                report.note(format!(
                    "{name}: the site does not take text transfers; sending it as it is"
                ));
                for place in [&source.place, &target.place] {
                    if let Ok(link) = ends.site(place) {
                        link.binary_only = true;
                    }
                }
                ascii = false;
            }
            Err(failure) if failure.retry && compressing(ends) => {
                // Some servers choke on compressed data that expands a great
                // deal (ProFTPD does on uploads): the same transfer without
                // compression is worth one more go before giving up.
                report.note(format!(
                    "{name}: the compressed transfer failed ({}); sending it again without compression",
                    failure.reason
                ));
                for place in [&source.place, &target.place] {
                    if let Ok(link) = ends.site(place) {
                        link.give_up_compression();
                    }
                }
            }
            other => break other?,
        }
    };

    // A binary file that arrived at a different size did not arrive.
    if !ascii
        && matches!(direction, Direction::Download | Direction::Upload)
        && let Some(expected) = source_facts.size
        && offset + moved != expected
    {
        return Err(Failure::again(format!(
            "{name}: {} bytes arrived of {expected}",
            offset + moved
        )));
    }

    if preserve && let Some((seconds, _)) = source_facts.modified {
        keep_date(target, seconds, ends, report).await;
    }
    Ok(Outcome::Done(moved))
}

/// One movement of bytes from a source to a target.
#[derive(Clone, Copy)]
struct Movement<'a> {
    direction: Direction,
    source: &'a Location,
    target: &'a Location,
    /// Bytes already at the target that are kept.
    offset: u64,
    /// Whether the file goes as text.
    ascii: bool,
    /// The size of the source, when known.
    total: Option<u64>,
}

/// Moves the bytes of one file. Returns how many were moved.
#[expect(clippy::too_many_lines, reason = "one arm per kind of transfer")]
async fn move_bytes(
    movement: Movement<'_>,
    ends: &mut Ends<'_>,
    shared: &Shared,
    report: &Report<'_>,
) -> Result<u64, Failure> {
    let Movement {
        direction,
        source,
        target,
        offset,
        ascii,
        ..
    } = movement;
    let settings = &shared.settings;
    let progress = Progress::new(report.id, report.events.clone(), offset);
    let limit_for = |limiter: &Limiter, link: &Link| {
        let exempt = settings.transfer.no_speed_limit_on_local_network
            && link.peer_ip().is_some_and(is_local_network);
        if exempt {
            Limiter::new(0)
        } else {
            limiter.clone()
        }
    };
    let moved = match direction {
        Direction::Download => {
            let link = ends.site(&source.place)?;
            let path = local_path(&target.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| Failure::of_local(parent, &error))?;
            }
            // FlashFXP "Check for free space before download".
            if settings.transfer.check_free_space
                && let Some(parent) = path.parent()
                && let Some(size) = movement.total
            {
                let free = fs4::available_space(parent).ok();
                enough_space(free, size.saturating_sub(offset))
                    .map_err(|reason| Failure::fatal(&format!("{}: {reason}", path.display())))?;
            }
            let mut file = tokio::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(offset == 0)
                .open(&path)
                .await
                .map_err(|error| Failure::of_local(&path, &error))?;
            if offset > 0 {
                file.set_len(offset)
                    .await
                    .map_err(|error| Failure::of_local(&path, &error))?;
                file.seek(std::io::SeekFrom::Start(offset))
                    .await
                    .map_err(|error| Failure::of_local(&path, &error))?;
            }
            // FlashFXP `DiskBuffer`: what arrives is gathered in memory and
            // written to the disk so much at a time, and in any case
            // before each report of how far the transfer is.
            let buffered = tokio::io::BufWriter::with_capacity(
                disk_buffer_bytes(settings.transfer.disk_buffer_kilobytes),
                file,
            );
            let counted = Counting {
                inner: Throttled::new(buffered, limit_for(&shared.download, link)),
                progress,
            };
            // Text arrives with CR LF line ends; here lines end as this
            // computer ends them.
            let mut sink: Box<dyn AsyncWrite + Unpin + Send> = if ascii && ascii::CONVERTS {
                Box::new(ascii::FromNetwork::new(counted))
            } else {
                Box::new(counted)
            };
            let received = link
                .download(source.path.as_bytes(), offset, &mut sink, ascii)
                .await;
            let flushed = sink.shutdown().await;
            let bytes = received.map_err(|error| site_failure(link, &error))?;
            flushed.map_err(|error| Failure::of_local(&path, &error))?;
            bytes
        }
        Direction::Upload => {
            let link = ends.site(&target.place)?;
            let path = local_path(&source.path);
            let mut file = tokio::fs::File::open(&path)
                .await
                .map_err(|error| Failure::of_local(&path, &error))?;
            if offset > 0 {
                file.seek(std::io::SeekFrom::Start(offset))
                    .await
                    .map_err(|error| Failure::of_local(&path, &error))?;
            }
            let counted = Counting {
                inner: Throttled::new(file, limit_for(&shared.upload, link)),
                progress,
            };
            // Text leaves with CR LF line ends, whatever this computer uses.
            let mut reader: Box<dyn AsyncRead + Unpin + Send> = if ascii && ascii::CONVERTS {
                Box::new(ascii::ToNetwork::new(counted))
            } else {
                Box::new(counted)
            };
            let sent = link
                .upload(target.path.as_bytes(), offset, &mut reader, ascii)
                .await;
            sent.map_err(|error| site_failure(link, &error))?
        }
        Direction::SiteToSite => {
            let (from, to) = ends.pair(&source.place, &target.place)?;
            // FlashFXP "Site to site method": straight from one server to
            // the other where both speak FTP and neither site says
            // otherwise; through this computer for everything else.
            let indirect = from.options.site_to_site_method == SiteToSiteMethod::Indirect
                || to.options.site_to_site_method == SiteToSiteMethod::Indirect;
            if indirect || !from.is_ftp() || !to.is_ftp() {
                let limits = (
                    limit_for(&shared.download, from),
                    limit_for(&shared.upload, to),
                );
                relay(movement, from, to, limits, progress).await?
            } else {
                direct(movement, from, to, report).await?
            }
        }
        Direction::LocalCopy => {
            let (from, to) = (local_path(&source.path), local_path(&target.path));
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| Failure::of_local(parent, &error))?;
            }
            tokio::fs::copy(&from, &to)
                .await
                .map_err(|error| Failure::of_local(&from, &error))?
        }
    };
    Ok(moved)
}

/// Whether what is still to arrive fits in the space that is free. Where
/// the system cannot say how much is free, the download is not held back.
fn enough_space(free: Option<u64>, needed: u64) -> Result<(), String> {
    match free {
        Some(free) if free < needed => Err(format!(
            "not enough free space: {needed} bytes are to arrive and {free} are free"
        )),
        _ => Ok(()),
    }
}

/// A transfer straight from one FTP server to the other (FXP).
async fn direct(
    movement: Movement<'_>,
    from: &mut Link,
    to: &mut Link,
    report: &Report<'_>,
) -> Result<u64, Failure> {
    let Movement {
        source,
        target,
        offset,
        total,
        ..
    } = movement;
    let allow_clear = from.options.allow_clear_site_to_site && to.options.allow_clear_site_to_site;
    let secure = from.options.secure_site_to_site && to.options.secure_site_to_site;
    // FlashFXP: the source listens, unless either site's box says otherwise.
    let passive = if from.options.source_uses_active_mode || to.options.target_uses_passive_mode {
        Side::Destination
    } else {
        Side::Source
    };
    // FlashFXP "Compression (MODE Z): FXP", when both sites ask for it.
    let compress = from.options.mode_z_site_to_site && to.options.mode_z_site_to_site;
    let (Some(source_session), Some(target_session)) = (from.ftp(), to.ftp()) else {
        return Err(Failure::fatal("not two FTP sites"));
    };
    let options = FxpOptions {
        protect: source_session.is_secure() && target_session.is_secure() && secure,
        when_unprotectable: if allow_clear {
            Unprotectable::Clear
        } else {
            Unprotectable::Fail
        },
        passive,
        offset,
        compress,
        ..FxpOptions::default()
    };
    let done = fxp::transfer(
        source_session,
        target_session,
        source.path.as_bytes(),
        target.path.as_bytes(),
        &options,
    )
    .await;
    to.forget(parent_of(&target.path).as_bytes());
    let outcome = done.map_err(|error| fxp_failure(from, to, &error))?;
    // Nothing passed through here to count: report the whole at once.
    let total = outcome.size.or(total).unwrap_or(0);
    report.events.send(Event::Progress {
        id: report.id,
        bytes: total,
        resumed_from: offset,
        bytes_per_second: 0,
    });
    Ok(total.saturating_sub(offset))
}

/// A transfer from one site to another through this computer: what one
/// sends is passed to the other as it arrives, and nothing is kept here.
/// It is how sites that cannot talk to each other exchange files: SFTP on
/// either side, or FlashFXP's "Indirect" method.
async fn relay(
    movement: Movement<'_>,
    from: &mut Link,
    to: &mut Link,
    limits: (Limiter, Limiter),
    progress: Progress,
) -> Result<u64, Failure> {
    let Movement {
        source,
        target,
        offset,
        ascii,
        total,
        ..
    } = movement;
    let (from_name, to_name) = (from.name.clone(), to.name.clone());
    let failed = |name: &str, error: &LinkError| Failure {
        reason: format!("{name}: {error}"),
        retry: error.worth_retrying(),
        dupes: error.dupes(),
    };
    let (received, sent) = {
        let (near, mut far) = tokio::io::duplex(256 * 1024);
        let mut sink = Throttled::new(near, limits.0);
        let fetching = async {
            let received = from
                .download(source.path.as_bytes(), offset, &mut sink, ascii)
                .await;
            // Closing our end is what tells the upload that this is all there is.
            let _ = sink.shutdown().await;
            drop(sink);
            received
        };
        tokio::pin!(fetching);
        // Nothing is asked of the target until the source has given
        // something, or has finished: a source that refuses leaves no
        // empty file behind at the other end.
        let mut head = vec![0u8; 64 * 1024];
        let (early, got) = tokio::select! {
            biased;
            done = &mut fetching => (Some(done), 0),
            read = far.read(&mut head) => (None, read.unwrap_or(0)),
        };
        if let Some(Err(error)) = &early {
            return Err(failed(&from_name, error));
        }
        head.truncate(got);
        let mut reader = Counting {
            inner: Throttled::new(std::io::Cursor::new(head).chain(far), limits.1),
            progress,
        };
        let sending = async {
            let sent = to
                .upload(target.path.as_bytes(), offset, &mut reader, ascii)
                .await;
            // A target that gave up must not leave the source writing into
            // a pipe nobody reads.
            drop(reader);
            sent
        };
        if let Some(received) = early {
            (received, sending.await)
        } else {
            tokio::join!(fetching, sending)
        }
    };
    // The side that failed first says why; the other only saw the pipe close.
    let failure = match (&received, &sent) {
        (_, Err(error)) if !is_broken_pipe(error) => Some(failed(&to_name, error)),
        (Err(error), _) => Some(failed(&from_name, error)),
        (Ok(_), Err(error)) => Some(failed(&to_name, error)),
        (Ok(_), Ok(_)) => None,
    };
    if let Some(failure) = failure {
        return Err(failure);
    }
    let (received, sent) = (received.unwrap_or(0), sent.unwrap_or(0));
    if received != sent {
        return Err(Failure::again(format!(
            "{}: {received} bytes left {from_name} and {sent} reached {to_name}",
            source.path
        )));
    }
    if !ascii
        && let Some(expected) = total
        && offset + sent != expected
    {
        return Err(Failure::again(format!(
            "{}: {} bytes arrived of {expected}",
            source.path,
            offset + sent
        )));
    }
    Ok(sent)
}

/// Whether an error is only the other half of the pipe having gone away.
fn is_broken_pipe(error: &LinkError) -> bool {
    use lightfxp_sftp::SftpError;
    let (LinkError::Ftp(FtpError::Io(error))
    | LinkError::Sftp(SftpError::Local(error) | SftpError::Io(error))) = error
    else {
        return false;
    };
    error.kind() == std::io::ErrorKind::BrokenPipe
}

/// Gives the destination the source's date. Failing to is worth a line in
/// the log and no more: the file itself arrived.
async fn keep_date(target: &Location, seconds: i64, ends: &mut Ends<'_>, report: &Report<'_>) {
    let Ok(unsigned) = u64::try_from(seconds) else {
        return;
    };
    match &target.place {
        Place::Local => {
            let path = local_path(&target.path);
            let set = std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(UNIX_EPOCH + Duration::from_secs(unsigned)));
            if let Err(error) = set {
                report.note(format!(
                    "{}: the date could not be set: {error}",
                    path.display()
                ));
            }
        }
        Place::Site { .. } => {
            let Ok(link) = ends.site(&target.place) else {
                return;
            };
            match link.set_date(target.path.as_bytes(), unsigned).await {
                Ok(_) => {}
                Err(error) => report.note(format!(
                    "{}: the date could not be set: {error}",
                    target.path
                )),
            }
        }
    }
}

/// Asks what to do about a file that already exists, and waits for the
/// answer; with "When asked, wait N seconds, then overwrite", not for ever.
async fn ask(
    report: &mut Report<'_>,
    item: &Item,
    source: Facts,
    target: Facts,
    timeout_seconds: u32,
) -> Answer {
    // An answer left over from an earlier question is not an answer to this one.
    while report.answers.try_recv().is_ok() {}
    report.events.send(Event::Ask {
        id: report.id,
        name: item.work.label(),
        source,
        target,
        timeout_seconds,
    });
    let answer = async { report.answers.recv().await.unwrap_or(Answer::Skip) };
    if timeout_seconds == 0 {
        answer.await
    } else {
        tokio::time::timeout(Duration::from_secs(u64::from(timeout_seconds)), answer)
            .await
            .unwrap_or(Answer::Overwrite)
    }
}

/// One entry of a folder, wherever the folder is.
struct Child {
    name: Vec<u8>,
    is_folder: bool,
    size: Option<u64>,
}

fn local_children(path: &std::path::Path, follow_links: bool) -> std::io::Result<Vec<Child>> {
    let mut children = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() && !follow_links {
            continue;
        }
        // Following a link, what counts is what it points to.
        let Ok(metadata) = std::fs::metadata(entry.path()) else {
            continue;
        };
        let name = entry.file_name();
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStrExt as _;
            name.as_bytes().to_vec()
        };
        #[cfg(not(unix))]
        let name = name.to_string_lossy().into_owned().into_bytes();
        children.push(Child {
            name,
            is_folder: metadata.is_dir(),
            size: metadata.is_file().then_some(metadata.len()),
        });
    }
    Ok(children)
}

fn remote_children(entries: &[Entry], follow_links: bool) -> Vec<Child> {
    entries
        .iter()
        .filter(|entry| !entry.is_dot_entry())
        .filter_map(|entry| {
            let is_folder = match entry.kind {
                EntryKind::Directory => true,
                EntryKind::File => false,
                // A link is taken for a file: asking for it follows it.
                EntryKind::Symlink if follow_links => false,
                EntryKind::Symlink | EntryKind::Other => return None,
            };
            Some(Child {
                name: entry.name.clone(),
                is_folder,
                size: if is_folder { None } else { entry.size },
            })
        })
        .collect()
}

async fn children_of(
    at: &Location,
    ends: &mut Ends<'_>,
    follow_links: bool,
) -> Result<Vec<Child>, Failure> {
    match &at.place {
        Place::Local => {
            let path = local_path(&at.path);
            local_children(&path, follow_links).map_err(|error| Failure::of_local(&path, &error))
        }
        Place::Site { .. } => {
            let link = ends.site(&at.place)?;
            // Listed afresh: what was there a while ago is not what is there now.
            link.forget(at.path.as_bytes());
            let listed = link
                .listing(at.path.as_bytes())
                .await
                .map(|entries| remote_children(entries, follow_links));
            listed.map_err(|error| site_failure(link, &error))
        }
    }
}

/// Makes sure a folder exists, and returns what is in it.
async fn ensure_folder(at: &Location, ends: &mut Ends<'_>) -> Result<Vec<Child>, Failure> {
    match &at.place {
        Place::Local => {
            let path = local_path(&at.path);
            std::fs::create_dir_all(&path).map_err(|error| Failure::of_local(&path, &error))?;
            local_children(&path, true).map_err(|error| Failure::of_local(&path, &error))
        }
        Place::Site { .. } => {
            let link = ends.site(&at.place)?;
            link.forget(at.path.as_bytes());
            link.forget(parent_of(&at.path).as_bytes());
            // Making it is the only reliable way to learn whether it was
            // there: asked to list a folder that does not exist, most
            // servers answer with an empty listing rather than an error.
            match link.mkdir(at.path.as_bytes()).await {
                Ok(()) => {
                    link.remember_empty(at.path.as_bytes());
                    Ok(Vec::new())
                }
                Err(refused) if refused.is_refusal() => {
                    // Refused: usually because it is there already, and then
                    // what it holds matters.
                    match link.listing(at.path.as_bytes()).await {
                        Ok(entries) => Ok(remote_children(entries, true)),
                        Err(_) => Err(site_failure(link, &refused)),
                    }
                }
                Err(error) => Err(site_failure(link, &error)),
            }
        }
    }
}

async fn folder(
    item: &Item,
    source: &Location,
    target: &Location,
    synchronization: Synchronization,
    ends: &mut Ends<'_>,
    shared: &Shared,
) -> Result<Outcome, Failure> {
    let direction = item
        .work
        .direction()
        .ok_or_else(|| Failure::fatal("not a transfer"))?;
    let source_options = options_at(ends, &source.place);
    let target_options = options_at(ends, &target.place);
    let settings = &shared.settings;

    if let Some(skipped) = skip_check(
        item,
        source,
        true,
        None,
        [source_options.as_ref(), target_options.as_ref()],
        shared,
    ) {
        return Ok(Outcome::Skipped(skipped));
    }

    let mut children = children_of(source, ends, settings.transfer.follow_symbolic_links).await?;
    if children.is_empty() && settings.filters.skip_empty_folders {
        return Ok(Outcome::Skipped(Skipped::EmptyFolder));
    }
    let already_there = ensure_folder(target, ends).await?;

    order_children(&mut children, &settings.filters.priority, |child| {
        (&child.name, child.is_folder)
    });
    let converted = |name: &[u8]| {
        target_name(
            name,
            direction,
            source_options.as_ref(),
            target_options.as_ref(),
        )
    };
    let mut items: Vec<Item> = children
        .iter()
        .map(|child| Item {
            manual: false,
            selective: item.selective.clone(),
            ..Item::new(Work::Transfer {
                folder: child.is_folder,
                source: Location {
                    place: source.place.clone(),
                    path: source.path.join(&child.name),
                },
                target: Location {
                    place: target.place.clone(),
                    path: target.path.join(&converted(&child.name)),
                },
                size: child.size,
                synchronization,
            })
        })
        .collect();

    // "One way with Delete": what the target has and the source lacks goes.
    if synchronization == Synchronization::OneWayWithDelete {
        let wanted: Vec<Vec<u8>> = children
            .iter()
            .map(|child| converted(&child.name))
            .collect();
        for extra in already_there
            .iter()
            .filter(|child| !wanted.contains(&child.name))
        {
            items.push(Item {
                manual: false,
                ..Item::new(Work::Delete {
                    at: Location {
                        place: target.place.clone(),
                        path: target.path.join(&extra.name),
                    },
                    folder: extra.is_folder,
                    include_subfolders: true,
                    mask: String::new(),
                })
            });
        }
    }
    Ok(Outcome::Expanded(items))
}

async fn delete(
    at: &Location,
    is_folder: bool,
    include_subfolders: bool,
    mask: &str,
    ends: &mut Ends<'_>,
) -> Result<(), Failure> {
    let everything = deletion_matches(mask, "\u{0}never-a-real-name");
    match &at.place {
        Place::Local => {
            let path = local_path(&at.path);
            if !is_folder {
                return std::fs::remove_file(&path)
                    .map_err(|error| Failure::of_local(&path, &error));
            }
            delete_local_folder(&path, include_subfolders, mask, everything)
        }
        Place::Site { .. } => {
            let link = ends.site(&at.place)?;
            link.forget(parent_of(&at.path).as_bytes());
            if !is_folder {
                let removed = link.delete(at.path.as_bytes()).await;
                return removed.map_err(|error| site_failure(link, &error));
            }
            // Folders are emptied from the deepest up: `stack` holds those
            // still to look into, `emptied` those to remove afterwards.
            let mut stack = vec![at.path.clone()];
            let mut emptied = Vec::new();
            while let Some(folder) = stack.pop() {
                link.forget(folder.as_bytes());
                let listed = link.listing(folder.as_bytes()).await.map(<[Entry]>::to_vec);
                let entries = listed.map_err(|error| site_failure(link, &error))?;
                for entry in entries.iter().filter(|entry| !entry.is_dot_entry()) {
                    let path = folder.join(&entry.name);
                    if entry.kind == EntryKind::Directory {
                        if include_subfolders {
                            stack.push(path);
                        }
                    } else if deletion_matches(mask, &String::from_utf8_lossy(&entry.name)) {
                        let removed = link.delete(path.as_bytes()).await;
                        removed.map_err(|error| site_failure(link, &error))?;
                    }
                }
                link.forget(folder.as_bytes());
                emptied.push(folder);
            }
            for folder in emptied.iter().rev() {
                let removed = link.rmdir(folder.as_bytes()).await;
                // With a mask, a folder that still holds other files stays.
                if let Err(error) = removed
                    && everything
                    && include_subfolders
                {
                    return Err(site_failure(link, &error));
                }
            }
            Ok(())
        }
    }
}

fn delete_local_folder(
    path: &std::path::Path,
    include_subfolders: bool,
    mask: &str,
    everything: bool,
) -> Result<(), Failure> {
    let failed = |path: &std::path::Path, error: &std::io::Error| Failure::of_local(path, error);
    let mut stack = vec![path.to_path_buf()];
    let mut emptied = Vec::new();
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|error| failed(&folder, &error))? {
            let entry = entry.map_err(|error| failed(&folder, &error))?;
            let kind = entry
                .file_type()
                .map_err(|error| failed(&entry.path(), &error))?;
            // A link to a folder is removed as a link: what it points to is not ours to empty.
            if kind.is_dir() {
                if include_subfolders {
                    stack.push(entry.path());
                }
            } else if deletion_matches(mask, &entry.file_name().to_string_lossy()) {
                std::fs::remove_file(entry.path())
                    .map_err(|error| failed(&entry.path(), &error))?;
            }
        }
        emptied.push(folder);
    }
    for folder in emptied.iter().rev() {
        if let Err(error) = std::fs::remove_dir(folder)
            && everything
            && include_subfolders
        {
            return Err(failed(folder, &error));
        }
    }
    Ok(())
}

async fn rename(place: &Place, from: &Name, to: &Name, ends: &mut Ends<'_>) -> Result<(), Failure> {
    match place {
        Place::Local => {
            let (from, to) = (local_path(from), local_path(to));
            std::fs::rename(&from, &to).map_err(|error| Failure::of_local(&from, &error))
        }
        Place::Site { .. } => {
            let link = ends.site(place)?;
            link.forget(parent_of(from).as_bytes());
            link.forget(parent_of(to).as_bytes());
            let renamed = link.rename(from.as_bytes(), to.as_bytes()).await;
            renamed.map_err(|error| site_failure(link, &error))
        }
    }
}

async fn command(
    place: &Place,
    line: &str,
    ends: &mut Ends<'_>,
    shared: &Shared,
) -> Result<(), Failure> {
    let link = ends.site(place)?;
    // FlashFXP "Interpret ; as raw command delimiter".
    let lines: Vec<&str> = if shared.settings.behaviour.semicolon_separates_raw_commands {
        line.split(';').collect()
    } else {
        vec![line]
    };
    for line in lines
        .into_iter()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let answered = link.command(line).await;
        if let Some(refusal) = answered.map_err(|error| site_failure(link, &error))? {
            return Err(Failure::fatal(&refusal));
        }
    }
    link.forget_listings();
    Ok(())
}

/// Deletes a file, or a folder with all it holds, at once: what a pane is
/// asked to do, as opposed to an item of the queue.
pub async fn delete_now(
    at: &Location,
    is_folder: bool,
    ends: &mut Ends<'_>,
    bin: Option<crate::service::Bin>,
) -> Result<(), String> {
    // FlashFXP `app.browser.delete.recycle`: what is deleted on this
    // computer goes to the system's bin, whole, when there is one to use.
    if let (Place::Local, Some(bin)) = (&at.place, bin) {
        return bin(&local_path(&at.path));
    }
    delete(at, is_folder, true, "", ends)
        .await
        .map_err(|failure| failure.reason)
}

/// Renames or moves something at once.
pub async fn rename_now(
    place: &Place,
    from: &Name,
    to: &Name,
    ends: &mut Ends<'_>,
) -> Result<(), String> {
    rename(place, from, to, ends)
        .await
        .map_err(|failure| failure.reason)
}

/// Makes a folder. One that is there already is an error here: whoever
/// asked for a new folder should hear that the name is taken.
pub async fn make_folder(at: &Location, ends: &mut Ends<'_>) -> Result<(), String> {
    match &at.place {
        Place::Local => {
            let path = local_path(&at.path);
            std::fs::create_dir(&path).map_err(|error| format!("{}: {error}", path.display()))
        }
        Place::Site { .. } => {
            let link = ends.site(&at.place).map_err(|failure| failure.reason)?;
            link.forget(parent_of(&at.path).as_bytes());
            let made = link.mkdir(at.path.as_bytes()).await;
            made.map_err(|error| site_failure(link, &error).reason)
        }
    }
}

/// Tries to bring back to order the connections a cancelled job left in the
/// middle of a transfer. One that cannot be is marked as broken.
pub async fn settle(links: &mut [Option<Link>; 2]) {
    for link in links.iter_mut().flatten() {
        link.settle().await;
    }
}

/// Reports bytes moved and the speed, a few times per second.
struct Progress {
    id: u64,
    events: Events,
    bytes: u64,
    /// What was there before this transfer began: where a resume started.
    already: u64,
    since: Instant,
    bytes_at_last_report: u64,
}

impl Progress {
    const INTERVAL: Duration = Duration::from_millis(200);

    fn new(id: u64, events: Events, already: u64) -> Self {
        Self {
            id,
            events,
            bytes: already,
            already,
            since: Instant::now(),
            bytes_at_last_report: already,
        }
    }

    fn add(&mut self, bytes: usize) {
        self.count(bytes);
        self.report_if_due();
    }

    /// Counts bytes without saying anything yet.
    fn count(&mut self, bytes: usize) {
        self.bytes += bytes as u64;
    }

    /// Whether it is time to say how far the transfer is.
    fn due(&self) -> bool {
        self.since.elapsed() >= Self::INTERVAL
    }

    fn report_if_due(&mut self) {
        let elapsed = self.since.elapsed();
        if elapsed >= Self::INTERVAL {
            self.report(elapsed);
        }
    }

    fn report(&mut self, elapsed: Duration) {
        let moved = self.bytes - self.bytes_at_last_report;
        let millis = u64::try_from(elapsed.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);
        self.events.send(Event::Progress {
            id: self.id,
            bytes: self.bytes,
            resumed_from: self.already,
            bytes_per_second: moved.saturating_mul(1000) / millis,
        });
        self.since = Instant::now();
        self.bytes_at_last_report = self.bytes;
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // The last word, so the interface shows where the transfer got to.
        self.report(self.since.elapsed());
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
        // What is said to have arrived is on the disk: before each
        // report, what was gathered in memory (FlashFXP's `DiskBuffer`) is
        // written out. A transfer that is dropped, or a process that dies,
        // loses nothing it had reported.
        if self.progress.due() {
            match Pin::new(&mut self.inner).poll_flush(cx) {
                Poll::Ready(Ok(())) => self.progress.report_if_due(),
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => return Poll::Pending,
            }
        }
        let written = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(count)) = written {
            self.progress.count(count);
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

    #[test]
    fn a_download_needs_room_for_what_is_still_to_arrive() {
        assert_eq!(enough_space(Some(1000), 1000), Ok(()));
        assert_eq!(enough_space(Some(1000), 0), Ok(()));
        assert_eq!(enough_space(Some(0), 0), Ok(()));
        assert_eq!(
            enough_space(None, u64::MAX),
            Ok(()),
            "unknown is not a refusal"
        );
        let refused = enough_space(Some(999), 1000).unwrap_err();
        assert!(
            refused.contains("1000") && refused.contains("999"),
            "{refused}"
        );
        // This computer says how much is free here, and it is not nothing.
        let here = fs4::available_space(std::env::temp_dir()).unwrap();
        assert!(here > 0);
    }

    #[test]
    fn parents() {
        assert_eq!(
            parent_of(&Name::from("/site/incoming/file.bin")),
            Name::from("/site/incoming")
        );
        assert_eq!(
            parent_of(&Name::from("/site/incoming/")),
            Name::from("/site")
        );
        assert_eq!(parent_of(&Name::from("/file.bin")), Name::from("/"));
        assert_eq!(parent_of(&Name::from("file.bin")), Name::default());
        assert_eq!(parent_of(&Name::from("/")), Name::default());
    }

    #[test]
    fn the_name_at_the_destination_follows_the_right_site_and_direction() {
        let lower = SiteOptions {
            case_conversion_download: CaseConversion::Lower,
            case_conversion_upload: CaseConversion::Upper,
            case_conversion_site_to_site: CaseConversion::FirstUpper,
            ..SiteOptions::default()
        };
        let plain = SiteOptions::default();
        let name = |direction, source: Option<&SiteOptions>, target: Option<&SiteOptions>| {
            String::from_utf8(target_name(b"MiXed.Bin", direction, source, target)).unwrap()
        };
        // A download follows the site it comes from, an upload the site it goes to.
        assert_eq!(name(Direction::Download, Some(&lower), None), "mixed.bin");
        assert_eq!(name(Direction::Upload, None, Some(&lower)), "MIXED.BIN");
        // Between sites the receiving one decides.
        assert_eq!(
            name(Direction::SiteToSite, Some(&plain), Some(&lower)),
            "Mixed.bin"
        );
        assert_eq!(
            name(Direction::SiteToSite, Some(&lower), Some(&plain)),
            "MiXed.Bin"
        );
        assert_eq!(name(Direction::LocalCopy, None, None), "MiXed.Bin");
        // A name that is not text is left as it is.
        assert_eq!(
            target_name(&[0xff, b'A'], Direction::Download, Some(&lower), None),
            [0xff, b'A']
        );
    }

    #[test]
    fn site_rules_replace_the_global_ones_only_when_there_are_any() {
        let mut settings = Settings::new();
        settings.rules.no_match = RuleAction::Skip;
        let untouched = SiteOptions::default();
        assert_eq!(
            rules_for(&settings, Some(&untouched)).no_match,
            RuleAction::Skip
        );
        assert_eq!(rules_for(&settings, None).no_match, RuleAction::Skip);
        let own = SiteOptions {
            transfer_rules: TransferRules {
                no_match: RuleAction::Overwrite,
                ..TransferRules::default()
            },
            ..SiteOptions::default()
        };
        assert_eq!(
            rules_for(&settings, Some(&own)).no_match,
            RuleAction::Overwrite
        );
    }

    #[test]
    fn what_a_remote_folder_holds() {
        let entry = |name: &str, kind| {
            let mut entry = Entry::new(name.as_bytes().to_vec(), kind);
            entry.size = Some(10);
            entry
        };
        let entries = [
            entry(".", EntryKind::Directory),
            entry("..", EntryKind::Directory),
            entry("file", EntryKind::File),
            entry("dir", EntryKind::Directory),
            entry("link", EntryKind::Symlink),
            entry("device", EntryKind::Other),
        ];
        let names = |follow| {
            remote_children(&entries, follow)
                .iter()
                .map(|child| String::from_utf8_lossy(&child.name).into_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(false), ["file", "dir"]);
        assert_eq!(
            names(true),
            ["file", "dir", "link"],
            "FlashFXP \"Follow symbolic links\""
        );
        let children = remote_children(&entries, true);
        assert_eq!(children[1].size, None, "a folder has no size to add up");
        assert!(children[1].is_folder && !children[2].is_folder);
    }

    #[test]
    fn deleting_a_local_folder_with_and_without_a_mask() {
        let make = || {
            let root = tempfile::tempdir().unwrap();
            let base = root.path().join("release");
            std::fs::create_dir_all(base.join("Sample")).unwrap();
            for file in ["a.r00", "a.nfo", "Sample/s.mkv", "Sample/s.nfo"] {
                std::fs::write(base.join(file), b"x").unwrap();
            }
            (root, base)
        };

        // Everything, sub-folders included: nothing is left.
        let (_root, base) = make();
        delete_local_folder(&base, true, "", true).unwrap();
        assert!(!base.exists());

        // A mask: only matching files go, and folders that still hold something stay.
        let (_root, base) = make();
        delete_local_folder(&base, true, "*.nfo", false).unwrap();
        assert!(base.join("a.r00").exists() && !base.join("a.nfo").exists());
        assert!(base.join("Sample/s.mkv").exists() && !base.join("Sample/s.nfo").exists());

        // Without sub-folders: they are not looked into, so the folder cannot go.
        let (_root, base) = make();
        delete_local_folder(&base, false, "", true).unwrap();
        assert!(!base.join("a.r00").exists());
        assert!(
            base.join("Sample/s.mkv").exists(),
            "the sub-folder was left alone"
        );
    }

    #[test]
    fn the_arguments_of_the_program_to_run_split_at_spaces_outside_quotes() {
        let file = "/home/me/my file.bin";
        assert_eq!(arguments("%f", file), [file]);
        assert_eq!(
            arguments("  --open   \"%f\"  -x ", file),
            ["--open", file, "-x"]
        );
        assert_eq!(
            arguments("--name=%f \"two words\" \"\"", file),
            ["--name=/home/me/my file.bin", "two words", ""]
        );
        assert!(arguments("   ", file).is_empty());
        // No shell is involved: what looks like one stays text.
        assert_eq!(
            arguments("%f;rm -rf $HOME", "a b"),
            ["a b;rm", "-rf", "$HOME"]
        );
    }

    #[test]
    fn the_disk_buffer_stays_within_what_flashfxp_allows() {
        assert_eq!(disk_buffer_bytes(256), 256 * 1024);
        assert_eq!(disk_buffer_bytes(0), 32 * 1024);
        assert_eq!(disk_buffer_bytes(31), 32 * 1024);
        assert_eq!(disk_buffer_bytes(2048), 2048 * 1024);
        assert_eq!(disk_buffer_bytes(u32::MAX), 2048 * 1024);
    }
}
