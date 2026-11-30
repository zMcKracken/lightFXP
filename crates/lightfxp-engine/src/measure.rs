// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP `DirSizeWorker`: how much a folder of this computer holds,
//! worked out aside while it waits in the queue, so that what is left to
//! transfer can be told before the folder is opened.

use std::path::Path;

/// The most entries looked at in one folder tree. Beyond this the size is
/// left unknown rather than half counted.
pub const MOST_ENTRIES: usize = 500_000;

/// How deep folders are gone into: a link that leads back up would
/// otherwise be followed for ever.
const DEEPEST: usize = 64;

/// The total size in bytes of the files under `folder`, as a transfer of
/// the folder would find them: with `follow_links` what a link points to
/// counts, without it links count for nothing. `None` when the folder
/// cannot be read or holds more than [`MOST_ENTRIES`] entries; a folder
/// inside it that cannot be read counts for nothing.
#[must_use]
pub fn folder_size(folder: &Path, follow_links: bool) -> Option<u64> {
    let mut total = 0u64;
    let mut seen = 0usize;
    let mut stack = vec![(folder.to_path_buf(), 0usize)];
    while let Some((next, depth)) = stack.pop() {
        let entries = match std::fs::read_dir(&next) {
            Ok(entries) => entries,
            Err(_) if depth > 0 => continue,
            Err(_) => return None,
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                return None;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() && !follow_links {
                continue;
            }
            // Following a link, what counts is what it points to.
            let Ok(facts) = std::fs::metadata(entry.path()) else {
                continue;
            };
            if facts.is_dir() {
                if depth < DEEPEST {
                    stack.push((entry.path(), depth + 1));
                }
            } else if facts.is_file() {
                total = total.saturating_add(facts.len());
            }
        }
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_weighs_what_the_files_under_it_weigh() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("release");
        std::fs::create_dir_all(folder.join("sub/deeper")).unwrap();
        std::fs::create_dir(folder.join("empty")).unwrap();
        std::fs::write(folder.join("a.bin"), vec![0u8; 1000]).unwrap();
        std::fs::write(folder.join("sub/b.bin"), vec![0u8; 234]).unwrap();
        std::fs::write(folder.join("sub/deeper/c.bin"), vec![0u8; 5]).unwrap();
        std::fs::write(folder.join("sub/deeper/none.bin"), b"").unwrap();
        // Beside the folder, not in it.
        std::fs::write(root.path().join("outside.bin"), vec![0u8; 77_777]).unwrap();
        for follow_links in [false, true] {
            assert_eq!(folder_size(&folder, follow_links), Some(1239));
            assert_eq!(folder_size(&folder.join("empty"), follow_links), Some(0));
            // Not there, or not a folder: unknown, not zero.
            assert_eq!(
                folder_size(&root.path().join("missing"), follow_links),
                None
            );
            assert_eq!(folder_size(&folder.join("a.bin"), follow_links), None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_count_only_if_transfers_follow_them() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("release");
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("big.bin"), vec![0u8; 50_000]).unwrap();
        std::fs::write(folder.join("own.bin"), vec![0u8; 10]).unwrap();
        std::os::unix::fs::symlink(&elsewhere, folder.join("to-folder")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("big.bin"), folder.join("to-file")).unwrap();
        std::os::unix::fs::symlink(root.path().join("nowhere"), folder.join("broken")).unwrap();
        assert_eq!(folder_size(&folder, false), Some(10));
        assert_eq!(folder_size(&folder, true), Some(100_010));

        // A link back up is followed only so far (by the system, or by
        // this): it ends, with a figure.
        let round = root.path().join("round");
        std::fs::create_dir_all(&round).unwrap();
        std::fs::write(round.join("one.bin"), vec![0u8; 3]).unwrap();
        std::os::unix::fs::symlink(&round, round.join("again")).unwrap();
        assert_eq!(folder_size(&round, false), Some(3));
        let followed = folder_size(&round, true).unwrap();
        assert!(followed > 3 && followed.is_multiple_of(3), "{followed}");
        assert!(followed <= 3 * (DEEPEST as u64 + 1), "{followed}");
    }
}
