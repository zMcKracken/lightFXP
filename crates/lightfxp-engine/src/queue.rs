// SPDX-License-Identifier: GPL-3.0-or-later

//! The transfer queue: an ordered list worked through from the top, one
//! item at a time, the way FlashFXP's is.
//!
//! This module is the list and its rules: what an item is, which one comes
//! next, how items move, what a folder turns into when it is opened, and
//! how the list is written to a file and read back. Nothing here touches
//! the network.
//!
//! Finished items leave the queue. A queue file therefore holds exactly
//! what is still to be done, and a queue restored after a crash neither
//! repeats nor forgets anything: an item that was in progress is waiting
//! again, and the transfer rules decide what to do with the part of the
//! file that already arrived.

use std::fmt;

use lightfxp_config::rules::mask_matches;
use serde::{Deserialize, Serialize};

/// The layout version of a queue file.
pub const QUEUE_SCHEMA_VERSION: u32 = 1;

/// A path or a name as a server gave it: bytes, usually text.
///
/// Written to files as plain text when it is valid UTF-8, which it nearly
/// always is, and as a list of bytes otherwise, so that nothing is lost.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Name(pub Vec<u8>);

impl Name {
    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The text, with anything that is not UTF-8 replaced.
    #[must_use]
    pub fn lossy(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }

    /// The last component of a path.
    #[must_use]
    pub fn file_name(&self) -> &[u8] {
        let trimmed = self.0.strip_suffix(b"/").unwrap_or(&self.0);
        trimmed
            .rsplit(|byte| *byte == b'/')
            .next()
            .unwrap_or(trimmed)
    }

    /// This path with `name` added as a further component.
    #[must_use]
    pub fn join(&self, name: &[u8]) -> Self {
        let mut path = self.0.clone();
        if !path.ends_with(b"/") && !path.is_empty() {
            path.push(b'/');
        }
        path.extend_from_slice(name);
        Self(path)
    }

    /// Whether `other` is this path or lies inside it.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        let base = self.0.strip_suffix(b"/").unwrap_or(&self.0);
        other
            .0
            .strip_prefix(base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().to_vec())
    }
}

impl From<&[u8]> for Name {
    fn from(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.lossy())
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.lossy())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum NameOnDisk {
    Text(String),
    Bytes { bytes: Vec<u8> },
}

impl Serialize for Name {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match std::str::from_utf8(&self.0) {
            Ok(text) => NameOnDisk::Text(text.to_owned()),
            Err(_) => NameOnDisk::Bytes {
                bytes: self.0.clone(),
            },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match NameOnDisk::deserialize(deserializer)? {
            NameOnDisk::Text(text) => Self(text.into_bytes()),
            NameOnDisk::Bytes { bytes } => Self(bytes),
        })
    }
}

/// Where a file lives: this computer, or a site.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// This computer.
    Local,
    /// A site.
    Site {
        /// What identifies the site: its identifier in the Site Manager, or
        /// its address for a quick connection.
        key: String,
        /// What to call it on screen.
        name: String,
    },
}

impl Place {
    /// The key of the site, when this is one.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Local => None,
            Self::Site { key, .. } => Some(key),
        }
    }

    /// Whether two places are the same place, whatever they are called.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local => Ok(()),
            Self::Site { name, .. } => f.write_str(name),
        }
    }
}

/// A file or folder somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Location {
    /// Where.
    pub place: Place,
    /// Its full path there.
    pub path: Name,
}

/// The kind of transfer, from where the two ends are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Site to this computer.
    Download,
    /// This computer to site.
    Upload,
    /// Site to site.
    SiteToSite,
    /// This computer to this computer.
    LocalCopy,
}

/// FlashFXP "Synchronization" of a queued transfer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Synchronization {
    /// One way: copy what the source has.
    #[default]
    OneWay,
    /// One way with Delete: also delete from the target what the source lacks.
    OneWayWithDelete,
}

/// What a queue item does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Work {
    /// Transfer a file or a folder.
    Transfer {
        /// Whether it is a folder, opened into its contents when reached.
        #[serde(default)]
        folder: bool,
        /// What to transfer.
        source: Location,
        /// Where to, with the name it will have.
        target: Location,
        /// The size in bytes, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<u64>,
        /// Whether to also delete from the target what the source lacks.
        #[serde(default)]
        synchronization: Synchronization,
    },
    /// Delete a file or a folder.
    Delete {
        /// What to delete.
        at: Location,
        /// Whether it is a folder.
        #[serde(default)]
        folder: bool,
        /// FlashFXP "Include sub-folders".
        #[serde(default = "yes")]
        include_subfolders: bool,
        /// FlashFXP "File Mask": masks separated by `;`. Empty for everything.
        #[serde(default)]
        mask: String,
    },
    /// Rename or move something within one place.
    Rename {
        /// Where.
        place: Place,
        /// The path now.
        from: Name,
        /// The path afterwards.
        to: Name,
    },
    /// Send a command to a site.
    Command {
        /// The site.
        place: Place,
        /// The command line.
        line: String,
    },
}

const fn yes() -> bool {
    true
}

impl Work {
    /// The kind of transfer, when this is one.
    #[must_use]
    pub fn direction(&self) -> Option<Direction> {
        let Self::Transfer { source, target, .. } = self else {
            return None;
        };
        Some(match (&source.place, &target.place) {
            (Place::Site { .. }, Place::Local) => Direction::Download,
            (Place::Local, Place::Site { .. }) => Direction::Upload,
            (Place::Site { .. }, Place::Site { .. }) => Direction::SiteToSite,
            (Place::Local, Place::Local) => Direction::LocalCopy,
        })
    }

    /// The name shown in the queue.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Transfer { source, .. } => {
                String::from_utf8_lossy(source.path.file_name()).into_owned()
            }
            Self::Delete { at, .. } => String::from_utf8_lossy(at.path.file_name()).into_owned(),
            Self::Rename { from, .. } => String::from_utf8_lossy(from.file_name()).into_owned(),
            Self::Command { line, .. } => line.clone(),
        }
    }
}

/// Where an item stands.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Not started, or to be tried again.
    #[default]
    Waiting,
    /// Being worked on right now. Never written to a file as such.
    Active,
    /// Tried and given up on, with the reason.
    Failed(String),
}

/// One entry of the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Identifies the item for as long as the queue lives. Not kept in files.
    #[serde(skip)]
    pub id: u64,
    /// What it does.
    #[serde(flatten)]
    pub work: Work,
    /// Where it stands.
    #[serde(default, skip_serializing_if = "is_waiting")]
    pub state: State,
    /// How many times it has been tried.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attempts: u32,
    /// Whether a person queued it, as opposed to it being found inside a
    /// queued folder: skip lists can tell the two apart.
    #[serde(default = "yes")]
    pub manual: bool,
    /// The Selective Transfer rule set that applies, by name. Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub selective: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature serde asks for"
)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

fn is_waiting(state: &State) -> bool {
    *state == State::Waiting
}

impl Item {
    /// A new item, queued by a person, waiting.
    #[must_use]
    pub const fn new(work: Work) -> Self {
        Self {
            id: 0,
            work,
            state: State::Waiting,
            attempts: 0,
            manual: true,
            selective: String::new(),
        }
    }
}

/// Where new items go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// After everything.
    Bottom,
    /// Before everything.
    Top,
    /// Right after the item with this identifier.
    After(u64),
}

/// FlashFXP "Move" in the queue's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// One place up.
    Up,
    /// One place down.
    Down,
    /// Before everything else.
    Top,
    /// After everything else.
    Bottom,
}

/// FlashFXP "Queue > Info".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Info {
    /// Files to transfer.
    pub files: usize,
    /// Folders to transfer.
    pub folders: usize,
    /// Deletions, renames and commands.
    pub commands: usize,
    /// Items that failed.
    pub failed: usize,
    /// The bytes of the files whose size is known.
    pub bytes: u64,
}

/// What to work on next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// This item.
    Item(u64),
    /// This deletion cannot be done: transfers of what it deletes failed
    /// even after being tried again.
    BlockedDeletion(u64),
    /// Nothing is waiting.
    Nothing,
}

/// The queue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// The layout version of the file this was read from.
    #[serde(default)]
    pub schema: u32,
    /// The items, in order.
    #[serde(default)]
    items: Vec<Item>,
    #[serde(skip)]
    next_id: u64,
    /// Deletions whose failed transfers have already been given a second go.
    #[serde(skip)]
    second_chances: Vec<u64>,
}

impl Queue {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self {
            schema: QUEUE_SCHEMA_VERSION,
            ..Self::default()
        }
    }

    /// The items, in order.
    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Whether there is nothing in the queue.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item with this identifier.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    // ---- Adding and removing ---------------------------------------------

    /// Adds items, giving each an identifier. Returns the identifiers and
    /// the index of the first one.
    pub fn add(&mut self, items: Vec<Item>, position: Position) -> (Vec<u64>, usize) {
        let at = match position {
            Position::Bottom => self.items.len(),
            Position::Top => 0,
            Position::After(id) => self
                .index_of(id)
                .map_or(self.items.len(), |index| index + 1),
        };
        let mut ids = Vec::with_capacity(items.len());
        let numbered: Vec<Item> = items
            .into_iter()
            .map(|mut item| {
                self.next_id += 1;
                item.id = self.next_id;
                ids.push(item.id);
                item
            })
            .collect();
        self.items.splice(at..at, numbered);
        (ids, at)
    }

    /// Removes items. One being worked on stays: it has to be aborted first.
    /// Returns the identifiers actually removed.
    pub fn remove(&mut self, ids: &[u64]) -> Vec<u64> {
        let mut removed = Vec::new();
        self.items.retain(|item| {
            let goes = ids.contains(&item.id) && item.state != State::Active;
            if goes {
                removed.push(item.id);
            }
            !goes
        });
        removed
    }

    /// FlashFXP "Clear": removes everything but the item being worked on.
    pub fn clear(&mut self) -> Vec<u64> {
        let all: Vec<u64> = self.items.iter().map(|item| item.id).collect();
        self.remove(&all)
    }

    /// FlashFXP "Failed > Clear All Failed".
    pub fn clear_failed(&mut self) -> Vec<u64> {
        let failed: Vec<u64> = self
            .items
            .iter()
            .filter(|item| matches!(item.state, State::Failed(_)))
            .map(|item| item.id)
            .collect();
        self.remove(&failed)
    }

    /// Takes an item that is done out of the queue.
    pub fn finish(&mut self, id: u64) -> Option<Item> {
        let index = self.index_of(id)?;
        Some(self.items.remove(index))
    }

    // ---- States ------------------------------------------------------------

    /// Marks an item as being worked on and counts the attempt.
    /// Gives a folder that waits to be transferred the size of what is in
    /// it. Returns whether there was such a folder to give it to.
    pub fn set_folder_size(&mut self, id: u64, bytes: u64) -> bool {
        match self.get_mut(id) {
            Some(Item {
                work: Work::Transfer {
                    folder: true, size, ..
                },
                state: State::Waiting,
                ..
            }) => {
                *size = Some(bytes);
                true
            }
            _ => false,
        }
    }

    pub fn start(&mut self, id: u64) {
        if let Some(item) = self.get_mut(id) {
            item.state = State::Active;
            item.attempts += 1;
        }
    }

    /// Puts an item that was being worked on back among the waiting ones,
    /// where it was or at the bottom.
    pub fn retry(&mut self, id: u64, at_bottom: bool) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        if let Some(item) = self.items.get_mut(index) {
            item.state = State::Waiting;
        }
        if at_bottom {
            let item = self.items.remove(index);
            self.items.push(item);
        }
    }

    /// Marks an item as failed. With `remove`, FlashFXP's "Remove failed
    /// transfers from queue", it leaves the queue instead.
    pub fn fail(&mut self, id: u64, reason: &str, remove: bool) {
        if remove {
            self.finish(id);
        } else if let Some(item) = self.get_mut(id) {
            item.state = State::Failed(reason.to_owned());
        }
    }

    /// FlashFXP "Failed > Reset Selected": failed items wait again, with
    /// their count of attempts back at zero.
    pub fn reset(&mut self, ids: &[u64]) -> Vec<u64> {
        let mut changed = Vec::new();
        for item in &mut self.items {
            if ids.contains(&item.id) && matches!(item.state, State::Failed(_)) {
                item.state = State::Waiting;
                item.attempts = 0;
                changed.push(item.id);
            }
        }
        changed
    }

    /// FlashFXP "Failed > Reset All Failed".
    pub fn reset_all_failed(&mut self) -> Vec<u64> {
        let all: Vec<u64> = self.items.iter().map(|item| item.id).collect();
        self.reset(&all)
    }

    /// FlashFXP "Failed > Mark As Failed": waiting items are set aside.
    pub fn mark_failed(&mut self, ids: &[u64], reason: &str) -> Vec<u64> {
        let mut changed = Vec::new();
        for item in &mut self.items {
            if ids.contains(&item.id) && item.state == State::Waiting {
                item.state = State::Failed(reason.to_owned());
                changed.push(item.id);
            }
        }
        changed
    }

    /// Items left "being worked on" by a run that ended badly wait again.
    pub fn recover(&mut self) {
        for item in &mut self.items {
            if item.state == State::Active {
                item.state = State::Waiting;
            }
        }
    }

    // ---- Order -------------------------------------------------------------

    /// Moves the selected items, keeping their order among themselves.
    /// Returns whether anything moved.
    pub fn move_items(&mut self, ids: &[u64], how: Move) -> bool {
        let before: Vec<u64> = self.items.iter().map(|item| item.id).collect();
        let selected = |item: &Item| ids.contains(&item.id);
        match how {
            Move::Top | Move::Bottom => {
                let (chosen, others): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.items)
                    .into_iter()
                    .partition(selected);
                self.items = if how == Move::Top {
                    chosen.into_iter().chain(others).collect()
                } else {
                    others.into_iter().chain(chosen).collect()
                };
            }
            Move::Up => {
                // Each selected item swaps with an unselected one just above.
                for index in 1..self.items.len() {
                    let (above, here) = (index - 1, index);
                    let swap = self.items.get(here).is_some_and(selected)
                        && self.items.get(above).is_some_and(|item| !selected(item));
                    if swap {
                        self.items.swap(above, here);
                    }
                }
            }
            Move::Down => {
                for index in (0..self.items.len().saturating_sub(1)).rev() {
                    let (here, below) = (index, index + 1);
                    let swap = self.items.get(here).is_some_and(selected)
                        && self.items.get(below).is_some_and(|item| !selected(item));
                    if swap {
                        self.items.swap(here, below);
                    }
                }
            }
        }
        before.iter().ne(self.items.iter().map(|item| &item.id))
    }

    /// The identifiers, in order.
    #[must_use]
    pub fn order(&self) -> Vec<u64> {
        self.items.iter().map(|item| item.id).collect()
    }

    // ---- What comes next ---------------------------------------------------

    /// The transfers that must succeed before a deletion may run: those
    /// whose source is what it deletes, or lies inside it.
    fn transfers_of(&self, deletion: &Location) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|item| match &item.work {
                Work::Transfer { source, .. } => {
                    source.place.same_as(&deletion.place) && deletion.path.contains(&source.path)
                }
                _ => false,
            })
            .collect()
    }

    /// The item to work on next: the first one waiting, except that a
    /// deletion waits for the transfers of what it deletes, wherever they
    /// are in the queue, including one that is running. If some of those failed they get one more try; if
    /// they fail again the deletion is not done.
    pub fn pick(&mut self) -> Next {
        let waiting: Vec<u64> = self
            .items
            .iter()
            .filter(|item| item.state == State::Waiting)
            .map(|item| item.id)
            .collect();
        for id in waiting {
            let Some(Work::Delete { at, .. }) = self.get(id).map(|item| &item.work) else {
                return Next::Item(id);
            };
            let transfers = self.transfers_of(at);
            if transfers.iter().any(|item| item.state == State::Active) {
                // Held back while one of them is running; something else can go.
                continue;
            }
            if let Some(first) = transfers.iter().find(|item| item.state == State::Waiting) {
                return Next::Item(first.id);
            }
            let failed: Vec<u64> = transfers
                .iter()
                .filter(|item| matches!(item.state, State::Failed(_)))
                .map(|item| item.id)
                .collect();
            if failed.is_empty() {
                return Next::Item(id);
            }
            if self.second_chances.contains(&id) {
                return Next::BlockedDeletion(id);
            }
            self.second_chances.push(id);
            self.reset(&failed);
            if let Some(first) = failed.first() {
                return Next::Item(*first);
            }
        }
        Next::Nothing
    }

    // ---- Folders -----------------------------------------------------------

    /// Replaces a folder with what was found inside it: the children take
    /// its place, in the order given, as items found automatically.
    /// Returns their identifiers and the index of the first.
    pub fn expand(&mut self, folder: u64, children: Vec<Item>) -> (Vec<u64>, usize) {
        let position = match self.index_of(folder) {
            Some(index) if index > 0 => self
                .items
                .get(index - 1)
                .map_or(Position::Top, |above| Position::After(above.id)),
            Some(_) => Position::Top,
            None => Position::Bottom,
        };
        self.finish(folder);
        let children = children
            .into_iter()
            .map(|mut child| {
                child.manual = false;
                child
            })
            .collect();
        self.add(children, position)
    }

    // ---- Figures -----------------------------------------------------------

    /// FlashFXP "Queue > Info".
    #[must_use]
    pub fn info(&self) -> Info {
        let mut info = Info::default();
        for item in &self.items {
            if matches!(item.state, State::Failed(_)) {
                info.failed += 1;
            }
            match &item.work {
                Work::Transfer { folder: true, .. } => info.folders += 1,
                Work::Transfer { size, .. } => {
                    info.files += 1;
                    info.bytes += size.unwrap_or(0);
                }
                _ => info.commands += 1,
            }
        }
        info
    }

    // ---- Files -------------------------------------------------------------

    /// The text of a queue file. With `only`, FlashFXP's "Save Selection",
    /// just those items.
    pub fn to_toml(&self, only: Option<&[u64]>) -> Result<String, toml::ser::Error> {
        let mut saved = Self {
            schema: QUEUE_SCHEMA_VERSION,
            items: self
                .items
                .iter()
                .filter(|item| only.is_none_or(|ids| ids.contains(&item.id)))
                .cloned()
                .collect(),
            ..Self::default()
        };
        // Nothing is "in progress" in a file.
        saved.recover();
        toml::to_string(&saved)
    }

    /// Reads a queue file. Items get fresh identifiers.
    pub fn from_toml(text: &str) -> Result<Self, QueueFileError> {
        let mut read: Self =
            toml::from_str(text).map_err(|error| QueueFileError::Malformed(error.to_string()))?;
        if read.schema > QUEUE_SCHEMA_VERSION {
            return Err(QueueFileError::Newer(read.schema));
        }
        let mut queue = Self::new();
        read.recover();
        queue.add(read.items, Position::Bottom);
        Ok(queue)
    }
}

/// Why a queue file could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QueueFileError {
    /// It is not a queue file.
    #[error("not a queue file: {0}")]
    Malformed(String),
    /// It was written by a newer version.
    #[error("the queue file was written by a newer version (layout {0})")]
    Newer(u32),
}

/// Orders what was found in a folder the way it will be transferred:
/// files matching the priority list first, in the list's order; then the
/// other files, by name; then the folders, by name.
pub fn order_children<T>(
    children: &mut [T],
    priority: &[String],
    name: impl Fn(&T) -> (&[u8], bool),
) {
    let key = |child: &T| {
        let (bytes, is_folder) = name(child);
        let text = String::from_utf8_lossy(bytes).into_owned();
        let rank = if is_folder {
            priority.len() + 1
        } else {
            priority
                .iter()
                .position(|mask| mask_matches(mask, &text))
                .unwrap_or(priority.len())
        };
        (rank, text.to_lowercase(), text)
    };
    children.sort_by_cached_key(key);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(key: &str) -> Place {
        Place::Site {
            key: key.to_owned(),
            name: format!("Site {key}"),
        }
    }

    fn at(place: Place, path: &str) -> Location {
        Location {
            place,
            path: Name::from(path),
        }
    }

    fn file(name: &str) -> Item {
        Item::new(Work::Transfer {
            folder: false,
            source: at(site("a"), &format!("/src/{name}")),
            target: at(Place::Local, &format!("/home/me/{name}")),
            size: Some(100),
            synchronization: Synchronization::OneWay,
        })
    }

    fn folder(name: &str) -> Item {
        Item::new(Work::Transfer {
            folder: true,
            source: at(site("a"), &format!("/src/{name}")),
            target: at(site("b"), &format!("/dst/{name}")),
            size: None,
            synchronization: Synchronization::OneWay,
        })
    }

    fn delete(path: &str) -> Item {
        Item::new(Work::Delete {
            at: at(site("a"), path),
            folder: true,
            include_subfolders: true,
            mask: String::new(),
        })
    }

    fn labels(queue: &Queue) -> Vec<String> {
        queue.items().iter().map(|item| item.work.label()).collect()
    }

    fn queue_of(names: &[&str]) -> (Queue, Vec<u64>) {
        let mut queue = Queue::new();
        let (ids, _) = queue.add(
            names.iter().map(|name| file(name)).collect(),
            Position::Bottom,
        );
        (queue, ids)
    }

    #[test]
    fn names_and_paths() {
        let path = Name::from("/site/incoming");
        assert_eq!(
            path.join(b"file.bin"),
            Name::from("/site/incoming/file.bin")
        );
        assert_eq!(Name::from("/").join(b"x"), Name::from("/x"));
        assert_eq!(Name::from("").join(b"x"), Name::from("x"));
        assert_eq!(Name::from("/a/b/c.txt").file_name(), b"c.txt");
        assert_eq!(Name::from("/a/b/").file_name(), b"b");
        assert_eq!(Name::from("plain").file_name(), b"plain");
        assert!(path.contains(&Name::from("/site/incoming")));
        assert!(path.contains(&Name::from("/site/incoming/a/b")));
        assert!(Name::from("/site/incoming/").contains(&Name::from("/site/incoming/a")));
        assert!(
            !path.contains(&Name::from("/site/incoming2/a")),
            "a longer name is another folder"
        );
        assert!(!path.contains(&Name::from("/site")));
        assert_eq!(Name(vec![b'a', 0xff]).lossy(), "a\u{fffd}");
    }

    #[test]
    fn directions() {
        let transfer = |source: Place, target: Place| {
            Work::Transfer {
                folder: false,
                source: at(source, "/a"),
                target: at(target, "/b"),
                size: None,
                synchronization: Synchronization::OneWay,
            }
            .direction()
        };
        assert_eq!(transfer(site("a"), Place::Local), Some(Direction::Download));
        assert_eq!(transfer(Place::Local, site("a")), Some(Direction::Upload));
        assert_eq!(transfer(site("a"), site("b")), Some(Direction::SiteToSite));
        assert_eq!(
            transfer(Place::Local, Place::Local),
            Some(Direction::LocalCopy)
        );
        assert_eq!(delete("/x").work.direction(), None);
    }

    #[test]
    fn adding_at_the_bottom_the_top_and_after_an_item() {
        let (mut queue, ids) = queue_of(&["a", "b", "c"]);
        assert_eq!(labels(&queue), ["a", "b", "c"]);
        assert_eq!(ids.len(), 3);
        assert!(ids.iter().all(|id| *id != 0));

        let (top, index) = queue.add(vec![file("first")], Position::Top);
        assert_eq!(index, 0);
        let (_, index) = queue.add(vec![file("x"), file("y")], Position::After(ids[0]));
        assert_eq!(index, 2);
        assert_eq!(labels(&queue), ["first", "a", "x", "y", "b", "c"]);
        // After an item that is gone: at the bottom.
        queue.add(vec![file("last")], Position::After(9999));
        assert_eq!(labels(&queue).last().unwrap(), "last");
        let unique: std::collections::BTreeSet<u64> = queue.order().into_iter().collect();
        assert_eq!(
            unique.len(),
            queue.items().len(),
            "identifiers are never reused"
        );
        assert!(queue.get(top[0]).is_some());
    }

    #[test]
    fn removing_never_takes_the_item_being_worked_on() {
        let (mut queue, ids) = queue_of(&["a", "b", "c"]);
        queue.start(ids[1]);
        assert_eq!(queue.remove(&[ids[0], ids[1]]), [ids[0]]);
        assert_eq!(labels(&queue), ["b", "c"]);
        assert_eq!(queue.clear(), [ids[2]]);
        assert_eq!(labels(&queue), ["b"]);
        assert!(queue.finish(ids[1]).is_some());
        assert!(queue.is_empty());
        assert!(queue.finish(ids[1]).is_none());
    }

    #[test]
    fn every_move() {
        let moved = |selected: &[usize], how: Move| {
            let (mut queue, ids) = queue_of(&["a", "b", "c", "d", "e"]);
            let chosen: Vec<u64> = selected.iter().map(|index| ids[*index]).collect();
            let changed = queue.move_items(&chosen, how);
            (labels(&queue).join(""), changed)
        };
        assert_eq!(moved(&[2], Move::Up), ("acbde".to_owned(), true));
        assert_eq!(moved(&[2], Move::Down), ("abdce".to_owned(), true));
        assert_eq!(moved(&[2], Move::Top), ("cabde".to_owned(), true));
        assert_eq!(moved(&[2], Move::Bottom), ("abdec".to_owned(), true));
        // A block moves together and keeps its order.
        assert_eq!(moved(&[1, 2], Move::Up), ("bcade".to_owned(), true));
        assert_eq!(moved(&[1, 2], Move::Down), ("adbce".to_owned(), true));
        assert_eq!(moved(&[1, 3], Move::Up), ("badce".to_owned(), true));
        assert_eq!(moved(&[1, 3], Move::Down), ("acbed".to_owned(), true));
        assert_eq!(moved(&[3, 1], Move::Top), ("bdace".to_owned(), true));
        assert_eq!(moved(&[3, 1], Move::Bottom), ("acebd".to_owned(), true));
        // At the edge nothing moves, and nothing is said to have.
        assert_eq!(moved(&[0], Move::Up), ("abcde".to_owned(), false));
        assert_eq!(moved(&[0, 1], Move::Up), ("abcde".to_owned(), false));
        assert_eq!(moved(&[4], Move::Down), ("abcde".to_owned(), false));
        assert_eq!(moved(&[0], Move::Top), ("abcde".to_owned(), false));
        assert_eq!(moved(&[], Move::Top), ("abcde".to_owned(), false));
        // The first of a block is stuck, the rest still closes up to it.
        assert_eq!(moved(&[0, 2], Move::Up), ("acbde".to_owned(), true));
    }

    #[test]
    fn the_queue_is_worked_from_the_top() {
        let (mut queue, ids) = queue_of(&["a", "b", "c"]);
        assert_eq!(queue.pick(), Next::Item(ids[0]));
        queue.start(ids[0]);
        assert_eq!(queue.get(ids[0]).unwrap().attempts, 1);
        assert_eq!(
            queue.pick(),
            Next::Item(ids[1]),
            "the active one is not offered again"
        );
        queue.finish(ids[0]);
        queue.fail(ids[1], "no", false);
        assert_eq!(
            queue.pick(),
            Next::Item(ids[2]),
            "failed items are passed over"
        );
        queue.finish(ids[2]);
        assert_eq!(queue.pick(), Next::Nothing);
        assert_eq!(labels(&queue), ["b"], "the failed one stays in the queue");
    }

    #[test]
    fn retrying_in_place_or_at_the_bottom() {
        let (mut queue, ids) = queue_of(&["a", "b", "c"]);
        queue.start(ids[0]);
        queue.retry(ids[0], false);
        assert_eq!(labels(&queue), ["a", "b", "c"]);
        assert_eq!(queue.pick(), Next::Item(ids[0]));
        queue.start(ids[0]);
        queue.retry(ids[0], true);
        assert_eq!(labels(&queue), ["b", "c", "a"]);
        assert_eq!(
            queue.get(ids[0]).unwrap().attempts,
            2,
            "attempts add up across retries"
        );
        assert_eq!(queue.pick(), Next::Item(ids[1]));
    }

    #[test]
    fn failed_items_can_be_removed_reset_cleared_and_marked() {
        let (mut queue, ids) = queue_of(&["a", "b", "c", "d"]);
        // "Remove failed transfers from queue".
        queue.start(ids[0]);
        queue.fail(ids[0], "gone", true);
        assert_eq!(labels(&queue), ["b", "c", "d"]);

        queue.start(ids[1]);
        queue.fail(ids[1], "refused", false);
        assert_eq!(
            queue.get(ids[1]).unwrap().state,
            State::Failed("refused".to_owned())
        );
        assert_eq!(queue.info().failed, 1);

        assert_eq!(
            queue.mark_failed(&[ids[2], ids[1]], "set aside"),
            [ids[2]],
            "only waiting items"
        );
        assert_eq!(
            queue.reset(&[ids[1], ids[3]]),
            [ids[1]],
            "only failed items"
        );
        assert_eq!(
            queue.get(ids[1]).unwrap().attempts,
            0,
            "a reset item starts afresh"
        );
        assert_eq!(queue.reset_all_failed(), [ids[2]]);
        assert_eq!(queue.info().failed, 0);

        queue.mark_failed(&[ids[1], ids[3]], "x");
        assert_eq!(queue.clear_failed(), [ids[1], ids[3]]);
        assert_eq!(labels(&queue), ["c"]);
    }

    #[test]
    fn a_deletion_waits_for_the_transfers_of_what_it_deletes() {
        let mut queue = Queue::new();
        // The deletion is queued first, the transfers of the folder's files after.
        let (deletion, _) = queue.add(vec![delete("/src/release")], Position::Bottom);
        let (unrelated, _) = queue.add(vec![file("other.bin")], Position::Bottom);
        let (inside, _) = queue.add(
            vec![file("release/a.r00"), file("release/a.r01")],
            Position::Bottom,
        );

        assert_eq!(
            queue.pick(),
            Next::Item(inside[0]),
            "the transfer goes first, wherever it is"
        );
        queue.finish(inside[0]);
        assert_eq!(queue.pick(), Next::Item(inside[1]));
        queue.start(inside[1]);
        assert_eq!(
            queue.pick(),
            Next::Item(unrelated[0]),
            "the deletion is held back while its last transfer runs; other work can go on"
        );
        queue.finish(inside[1]);
        assert_eq!(
            queue.pick(),
            Next::Item(deletion[0]),
            "nothing left to wait for"
        );
        queue.finish(deletion[0]);
        assert_eq!(queue.pick(), Next::Item(unrelated[0]));
    }

    #[test]
    fn a_deletion_gives_failed_transfers_one_more_try_then_gives_up() {
        let mut queue = Queue::new();
        let (transfers, _) = queue.add(
            vec![file("release/a.r00"), file("release/a.r01")],
            Position::Bottom,
        );
        let (deletion, _) = queue.add(vec![delete("/src/release")], Position::Bottom);
        // Another site's folder of the same path is not this one.
        let other = Item::new(Work::Delete {
            at: at(site("z"), "/src/release"),
            folder: true,
            include_subfolders: true,
            mask: String::new(),
        });
        let (other, _) = queue.add(vec![other], Position::Bottom);

        queue.start(transfers[0]);
        queue.finish(transfers[0]);
        queue.start(transfers[1]);
        queue.fail(transfers[1], "refused", false);

        // Reaching the deletion resets the failed transfer and runs it again.
        assert_eq!(queue.pick(), Next::Item(transfers[1]));
        assert_eq!(queue.get(transfers[1]).unwrap().state, State::Waiting);
        queue.start(transfers[1]);
        queue.fail(transfers[1], "refused again", false);

        // It failed again: the deletion must not run.
        assert_eq!(queue.pick(), Next::BlockedDeletion(deletion[0]));
        queue.fail(deletion[0], "its transfers failed", false);
        assert_eq!(
            queue.pick(),
            Next::Item(other[0]),
            "the other site's deletion is unaffected"
        );
    }

    #[test]
    fn a_folder_is_replaced_by_what_is_inside_it() {
        let mut queue = Queue::new();
        let (ids, _) = queue.add(
            vec![file("before"), folder("release"), file("after")],
            Position::Bottom,
        );
        let (children, index) = queue.expand(
            ids[1],
            vec![
                file("release/a.sfv"),
                file("release/a.r00"),
                folder("release/Sample"),
            ],
        );
        assert_eq!(index, 1);
        assert_eq!(
            labels(&queue),
            ["before", "a.sfv", "a.r00", "Sample", "after"]
        );
        assert!(
            children.iter().all(|id| !queue.get(*id).unwrap().manual),
            "found, not queued by hand"
        );
        assert!(queue.get(ids[0]).unwrap().manual);

        // A folder at the very top, and an empty one.
        let (top, _) = queue.add(vec![folder("first")], Position::Top);
        queue.expand(top[0], vec![file("first/x")]);
        assert_eq!(labels(&queue).first().unwrap(), "x");
        let (empty, _) = queue.add(vec![folder("empty")], Position::Bottom);
        let before = queue.items().len();
        assert!(queue.expand(empty[0], Vec::new()).0.is_empty());
        assert_eq!(queue.items().len(), before - 1);
    }

    #[test]
    fn children_are_ordered_priority_first_then_files_then_folders() {
        let priority = ["*.sfv".to_owned(), "*.nfo".to_owned()];
        let mut children = vec![
            ("Sample", true),
            ("b.r01", false),
            ("A.r00", false),
            ("info.nfo", false),
            ("check.sfv", false),
            ("Proof", true),
            ("z.SFV", false),
        ];
        order_children(&mut children, &priority, |(name, is_folder)| {
            (name.as_bytes(), *is_folder)
        });
        let names: Vec<&str> = children.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "check.sfv",
                "z.SFV",
                "info.nfo",
                "A.r00",
                "b.r01",
                "Proof",
                "Sample"
            ]
        );

        // A folder is never promoted by a mask meant for files.
        let mut children = vec![("x.sfv", true), ("a.bin", false)];
        order_children(&mut children, &priority, |(name, is_folder)| {
            (name.as_bytes(), *is_folder)
        });
        assert_eq!(children[0].0, "a.bin");

        // Without a priority list: files by name, then folders.
        let mut children = vec![("b", false), ("dir", true), ("A", false)];
        order_children(&mut children, &[], |(name, is_folder)| {
            (name.as_bytes(), *is_folder)
        });
        assert_eq!(
            children.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            ["A", "b", "dir"]
        );
    }

    #[test]
    fn info() {
        let mut queue = Queue::new();
        queue.add(
            vec![
                file("a"),
                file("b"),
                folder("dir"),
                delete("/x"),
                Item::new(Work::Command {
                    place: site("a"),
                    line: "SITE WHO".to_owned(),
                }),
                Item::new(Work::Rename {
                    place: site("a"),
                    from: Name::from("/a"),
                    to: Name::from("/b"),
                }),
            ],
            Position::Bottom,
        );
        assert_eq!(
            queue.info(),
            Info {
                files: 2,
                folders: 1,
                commands: 3,
                failed: 0,
                bytes: 200
            }
        );
        assert_eq!(Queue::new().info(), Info::default());
    }

    #[test]
    fn a_queue_file_holds_what_is_still_to_do() {
        let mut queue = Queue::new();
        let (ids, _) = queue.add(
            vec![
                file("done"),
                file("in progress"),
                file("failed"),
                folder("dir"),
                delete("/src/dir"),
                Item::new(Work::Command {
                    place: site("a"),
                    line: "SITE WHO".to_owned(),
                }),
                Item::new(Work::Rename {
                    place: Place::Local,
                    from: Name(vec![b'/', 0xff, b'x']),
                    to: Name::from("/tmp/renamed"),
                }),
            ],
            Position::Bottom,
        );
        queue.start(ids[0]);
        queue.finish(ids[0]);
        queue.start(ids[1]);
        queue.start(ids[2]);
        queue.fail(ids[2], "refused", false);

        let text = queue.to_toml(None).unwrap();
        let read = Queue::from_toml(&text).unwrap();
        assert_eq!(labels(&read), labels(&queue));
        assert!(
            !labels(&read).contains(&"done".to_owned()),
            "finished work is not repeated"
        );
        let states: Vec<&State> = read.items().iter().map(|item| &item.state).collect();
        assert_eq!(
            states[0],
            &State::Waiting,
            "what was in progress waits again"
        );
        assert_eq!(states[1], &State::Failed("refused".to_owned()));
        assert_eq!(read.items()[0].attempts, 1);
        // Everything else survives exactly, byte-for-byte names included.
        for (before, after) in queue.items().iter().zip(read.items()) {
            assert_eq!(before.work, after.work);
            assert_eq!(before.manual, after.manual);
        }
        assert!(
            read.items().iter().all(|item| item.id != 0),
            "identifiers are given afresh"
        );
        // And it can be written and read again without change.
        assert_eq!(
            Queue::from_toml(&read.to_toml(None).unwrap()).unwrap(),
            read
        );
    }

    #[test]
    fn saving_a_selection() {
        let (queue, ids) = queue_of(&["a", "b", "c"]);
        let text = queue.to_toml(Some(&[ids[2], ids[0]])).unwrap();
        assert_eq!(
            labels(&Queue::from_toml(&text).unwrap()),
            ["a", "c"],
            "in queue order"
        );
    }

    #[test]
    fn files_that_are_not_queues() {
        assert!(Queue::from_toml("").unwrap().is_empty());
        assert!(matches!(
            Queue::from_toml("items = 3").unwrap_err(),
            QueueFileError::Malformed(_)
        ));
        assert!(matches!(
            Queue::from_toml("[[items]]\nkind = \"teleport\"\n").unwrap_err(),
            QueueFileError::Malformed(_)
        ));
        assert_eq!(
            Queue::from_toml("schema = 99\n").unwrap_err(),
            QueueFileError::Newer(99)
        );
    }

    #[test]
    fn a_hand_written_file_needs_only_the_essentials() {
        let text = r#"
            [[items]]
            kind = "transfer"
            source = { place = { site = { key = "abc", name = "My site" } }, path = "/pub/file.bin" }
            target = { place = "local", path = "/home/me/file.bin" }

            [[items]]
            kind = "delete"
            at = { place = { site = { key = "abc", name = "My site" } }, path = "/pub/old" }

            [[items]]
            kind = "command"
            place = { site = { key = "abc", name = "My site" } }
            line = "SITE WHO"
        "#;
        let queue = Queue::from_toml(text).unwrap();
        assert_eq!(labels(&queue), ["file.bin", "old", "SITE WHO"]);
        let Work::Delete {
            include_subfolders,
            folder,
            ..
        } = &queue.items()[1].work
        else {
            panic!("a deletion");
        };
        assert!(
            *include_subfolders,
            "on unless told otherwise, as in FlashFXP"
        );
        assert!(!*folder);
        assert!(queue.items()[0].manual);
        assert_eq!(queue.items()[0].work.direction(), Some(Direction::Download));
    }
}
