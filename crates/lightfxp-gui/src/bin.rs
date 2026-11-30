// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP `app.browser.delete.recycle`: the system's bin, for what is
//! deleted on this computer. Only the program a person runs is given
//! this: the tests never put anything in anybody's bin.

use std::path::Path;

/// Moves a file or a folder to the bin of the system. A thing that cannot
/// go there (a disk without a bin, a bin that is full) stays where it is,
/// and the reason is given: turning the preference off deletes for good.
///
/// # Errors
///
/// What the system said, when it would not take the thing.
pub fn system(path: &Path) -> Result<(), String> {
    trash::delete(path)
        .map_err(|error| format!("{} could not be moved to the bin: {error}", path.display()))
}
