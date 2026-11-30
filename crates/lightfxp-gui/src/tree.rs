// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Folder Tree": the folders of a pane as a tree, beside its
//! list. This is what is known of them and which are shown open; the
//! drawing is in `ui::tree`.
//!
//! The tree holds what the pane has been shown: a folder has branches once
//! it was listed. Nothing is listed for the tree's own sake, so a site is
//! never asked more than the lists already ask it.

use std::collections::{BTreeMap, BTreeSet};

/// How the paths of a pane are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paths {
    /// As a site writes them: parts divided by `/`, whatever the system
    /// the program runs on.
    Site,
    /// As this computer writes them.
    Computer,
}

impl Paths {
    /// The folders `path` is in, from the top down, and `path` itself last.
    #[must_use]
    pub fn chain(self, path: &str) -> Vec<String> {
        match self {
            Self::Site => {
                let trimmed = path.trim_end_matches('/');
                if !path.starts_with('/') {
                    // Not from the top: nothing is known of what is above.
                    return if trimmed.is_empty() {
                        Vec::new()
                    } else {
                        vec![trimmed.to_owned()]
                    };
                }
                let mut chain = vec!["/".to_owned()];
                let mut so_far = String::new();
                for part in trimmed.split('/').filter(|part| !part.is_empty()) {
                    so_far.push('/');
                    so_far.push_str(part);
                    chain.push(so_far.clone());
                }
                chain
            }
            Self::Computer => {
                if path.is_empty() {
                    return Vec::new();
                }
                let mut chain: Vec<String> = std::path::Path::new(path)
                    .ancestors()
                    .filter(|above| !above.as_os_str().is_empty())
                    .map(|above| above.to_string_lossy().into_owned())
                    .collect();
                chain.reverse();
                chain
            }
        }
    }

    /// The path of what is called `name` in `folder`.
    #[must_use]
    pub fn child(self, folder: &str, name: &str) -> String {
        match self {
            Self::Site => {
                if folder.ends_with('/') {
                    format!("{folder}{name}")
                } else {
                    format!("{folder}/{name}")
                }
            }
            Self::Computer => std::path::Path::new(folder)
                .join(name)
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// Whether `path` is `folder` or something in it.
    #[must_use]
    pub fn is_within(self, path: &str, folder: &str) -> bool {
        match self {
            Self::Site => path
                .strip_prefix(folder.trim_end_matches('/'))
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
            Self::Computer => std::path::Path::new(path).starts_with(folder),
        }
    }

    /// What a folder is called: the last part of its path, or the whole of
    /// it for the top.
    #[must_use]
    pub fn name(self, path: &str) -> String {
        match self {
            Self::Site => match path.trim_end_matches('/').rsplit_once('/') {
                Some((_, name)) if !name.is_empty() => name.to_owned(),
                _ => path.to_owned(),
            },
            Self::Computer => std::path::Path::new(path).file_name().map_or_else(
                || path.to_owned(),
                |name| name.to_string_lossy().into_owned(),
            ),
        }
    }
}

/// One line of the tree as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The folder's whole path.
    pub path: String,
    /// What it is called.
    pub name: String,
    /// How far from the top it is: the top itself is 0.
    pub depth: usize,
    /// Whether folders are known to be in it.
    pub branches: bool,
    /// Whether those are shown.
    pub open: bool,
    /// Whether it is the folder the pane shows.
    pub current: bool,
}

/// What is known of the folders of one pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderTree {
    /// The folders in each folder that was listed, by its path.
    known: BTreeMap<String, Vec<String>>,
    /// The folders whose branches are shown.
    open: BTreeSet<String>,
    /// The folder the pane shows: the one listed last.
    shown: String,
    /// FlashFXP "Double click to change folder": the one a single click
    /// chose, which the pane does not show yet.
    pub picked: Option<String>,
}

impl FolderTree {
    /// A folder was listed: `folders` are the names of those in it. The
    /// folders above it are opened so that it can be seen; the folder
    /// itself only with FlashFXP's "Auto expand folders".
    pub fn visited(&mut self, paths: Paths, path: &str, mut folders: Vec<String>, expand: bool) {
        let chain = paths.chain(path);
        let Some((shown, above)) = chain.split_last() else {
            return;
        };
        folders.sort_by(|one, other| {
            one.to_lowercase()
                .cmp(&other.to_lowercase())
                .then_with(|| one.cmp(other))
        });
        folders.dedup();
        // What was under a folder that is no longer there is forgotten.
        let gone: Vec<String> = self
            .known
            .get(shown)
            .into_iter()
            .flatten()
            .filter(|name| !folders.contains(name))
            .map(|name| paths.child(shown, name))
            .collect();
        for under in &gone {
            self.known.retain(|path, _| !paths.is_within(path, under));
            self.open.retain(|path| !paths.is_within(path, under));
        }
        self.known.insert(shown.clone(), folders);
        self.shown.clone_from(shown);
        self.open.extend(above.iter().cloned());
        if expand {
            self.open.insert(shown.clone());
        }
        self.picked = None;
    }

    /// Shows the branches of a folder, or puts them away.
    pub fn toggle(&mut self, path: &str) {
        if !self.open.remove(path) {
            self.open.insert(path.to_owned());
        }
    }

    /// Whether the branches of a folder are shown.
    #[must_use]
    pub fn is_open(&self, path: &str) -> bool {
        self.open.contains(path)
    }

    /// The lines to draw, from the top down.
    #[must_use]
    pub fn nodes(&self, paths: Paths) -> Vec<Node> {
        let chain = paths.chain(&self.shown);
        let mut nodes = Vec::new();
        if let Some(top) = chain.first() {
            self.add(paths, top, 0, &chain, &mut nodes);
        }
        nodes
    }

    fn add(&self, paths: Paths, path: &str, depth: usize, chain: &[String], nodes: &mut Vec<Node>) {
        // The folders known to be here, and the one the pane went through
        // to get where it is, even if this folder was never listed.
        let mut within: Vec<String> = self
            .known
            .get(path)
            .into_iter()
            .flatten()
            .map(|name| paths.child(path, name))
            .collect();
        let through = chain
            .iter()
            .position(|above| above == path)
            .and_then(|at| chain.get(at + 1));
        if let Some(through) = through
            && !within.contains(through)
        {
            within.push(through.clone());
            within.sort_by_key(|under| paths.name(under).to_lowercase());
        }
        let open = self.open.contains(path);
        nodes.push(Node {
            path: path.to_owned(),
            name: paths.name(path),
            depth,
            branches: !within.is_empty(),
            open,
            current: chain.last().is_some_and(|shown| shown == path),
        });
        if open {
            for under in &within {
                self.add(paths, under, depth + 1, chain, nodes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(nodes: &[Node]) -> Vec<String> {
        nodes
            .iter()
            .map(|node| format!("{}{}", "  ".repeat(node.depth), node.name))
            .collect()
    }

    fn owned(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_paths_of_a_site_are_taken_apart_and_put_together() {
        let site = Paths::Site;
        assert_eq!(site.chain("/"), ["/"]);
        assert_eq!(
            site.chain("/site/incoming"),
            ["/", "/site", "/site/incoming"]
        );
        assert_eq!(site.chain("/site/incoming/"), site.chain("/site/incoming"));
        assert_eq!(site.chain("//site"), ["/", "/site"]);
        assert_eq!(site.chain("home/user"), ["home/user"], "not from the top");
        assert!(site.chain("").is_empty());
        assert_eq!(site.child("/", "site"), "/site");
        assert_eq!(site.child("/site", "incoming"), "/site/incoming");
        assert_eq!(site.name("/site/incoming"), "incoming");
        assert_eq!(site.name("/"), "/");
        // A name with a backslash is one name on a site.
        assert_eq!(site.chain("/a\\b"), ["/", "/a\\b"]);
        assert_eq!(site.name("/a\\b"), "a\\b");
    }

    #[test]
    fn the_paths_of_this_computer_follow_the_system() {
        let computer = Paths::Computer;
        let folder = std::env::temp_dir().join("one").join("two");
        let written = folder.to_string_lossy().into_owned();
        let chain = computer.chain(&written);
        assert_eq!(chain.last(), Some(&written));
        assert!(chain.len() >= 3, "{chain:?}");
        // Each is in the one before.
        for pair in chain.windows(2) {
            assert_eq!(
                std::path::Path::new(&pair[1]).parent(),
                Some(std::path::Path::new(&pair[0]))
            );
        }
        assert_eq!(computer.name(&written), "two");
        let top = chain.first().unwrap();
        assert_eq!(&computer.name(top), top, "the top is called as it is");
        let parent = folder.parent().unwrap().to_string_lossy().into_owned();
        assert_eq!(computer.child(&parent, "two"), written);
        assert!(computer.chain("").is_empty());
    }

    #[test]
    fn the_tree_shows_what_was_listed_down_to_where_the_pane_is() {
        let mut tree = FolderTree::default();
        // Straight into a folder: the way there is shown, nothing beside it.
        tree.visited(
            Paths::Site,
            "/site/incoming",
            owned(&["beta", "Alpha"]),
            false,
        );
        let nodes = tree.nodes(Paths::Site);
        assert_eq!(names(&nodes), ["/", "  site", "    incoming"]);
        let shown = nodes.last().unwrap();
        assert!(shown.current && shown.branches && !shown.open);
        assert_eq!(nodes.iter().filter(|node| node.current).count(), 1);

        // Its branches come out when asked for, in order whatever the case.
        tree.toggle("/site/incoming");
        assert!(tree.is_open("/site/incoming"));
        assert_eq!(
            names(&tree.nodes(Paths::Site)),
            ["/", "  site", "    incoming", "      Alpha", "      beta"]
        );

        // Up one: the folders beside the one that was shown appear.
        tree.visited(
            Paths::Site,
            "/site",
            owned(&["requests", "incoming"]),
            false,
        );
        assert_eq!(
            names(&tree.nodes(Paths::Site)),
            [
                "/",
                "  site",
                "    incoming",
                "      Alpha",
                "      beta",
                "    requests"
            ],
            "the folder above was open already, and what was open stays so"
        );
        // A folder never listed has no branches to show.
        let nodes = tree.nodes(Paths::Site);
        let requests = nodes.iter().find(|node| node.name == "requests").unwrap();
        assert!(!requests.branches && !requests.open && requests.depth == 2);

        // Put away, and the pane's folder is no longer in sight.
        tree.toggle("/site");
        assert_eq!(names(&tree.nodes(Paths::Site)), ["/", "  site"]);
    }

    #[test]
    fn a_folder_opens_by_itself_only_if_told_to() {
        let mut closed = FolderTree::default();
        closed.visited(Paths::Site, "/", owned(&["a", "b"]), false);
        assert_eq!(names(&closed.nodes(Paths::Site)), ["/"]);

        let mut opened = FolderTree::default();
        opened.visited(Paths::Site, "/", owned(&["a", "b"]), true);
        assert_eq!(names(&opened.nodes(Paths::Site)), ["/", "  a", "  b"]);
        opened.visited(Paths::Site, "/a", owned(&["deep"]), true);
        assert_eq!(
            names(&opened.nodes(Paths::Site)),
            ["/", "  a", "    deep", "  b"]
        );
        // Going there is what a single click chose: nothing stays picked.
        opened.picked = Some("/b".to_owned());
        opened.visited(Paths::Site, "/b", Vec::new(), true);
        assert_eq!(opened.picked, None);
        let nodes = opened.nodes(Paths::Site);
        let b = nodes.iter().find(|node| node.name == "b").unwrap();
        assert!(b.current && !b.branches);
    }

    #[test]
    fn what_is_no_longer_there_is_forgotten() {
        let mut tree = FolderTree::default();
        tree.visited(Paths::Site, "/", owned(&["old", "kept"]), true);
        tree.visited(Paths::Site, "/old", owned(&["inside"]), true);
        tree.visited(Paths::Site, "/old/inside", owned(&["deeper"]), true);
        tree.visited(Paths::Site, "/older", owned(&["other"]), true);
        tree.visited(Paths::Site, "/", owned(&["kept"]), true);
        assert_eq!(names(&tree.nodes(Paths::Site)), ["/", "  kept"]);
        // A folder of that name made again starts with nothing known.
        tree.visited(Paths::Site, "/", owned(&["old", "kept", "old"]), true);
        let nodes = tree.nodes(Paths::Site);
        assert_eq!(names(&nodes), ["/", "  kept", "  old"]);
        assert!(
            nodes
                .iter()
                .all(|node| node.name != "old" || !node.branches)
        );
        assert!(!tree.is_open("/old") && !tree.is_open("/old/inside"));
        assert!(tree.is_open("/older"), "a longer name is another folder");
        assert!(Paths::Site.is_within("/a/b", "/a") && Paths::Site.is_within("/a", "/a/"));
        assert!(!Paths::Site.is_within("/ab", "/a"));
        assert!(Paths::Site.is_within("/anything", "/"));
        // A pane that shows nothing has no tree.
        assert!(FolderTree::default().nodes(Paths::Site).is_empty());
    }
}
