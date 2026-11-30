// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "View" and "Edit": a file of a site is fetched into a folder of
//! this computer, opened with a program, and, when edited, watched so that
//! what is saved can go back to the site. Nothing here draws or talks to
//! the network: this is what is kept about each file, and how programs
//! are started.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use lightfxp_engine::service::PaneId;

/// What a file is opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opener {
    /// The program this system opens such files with.
    System,
    /// The viewer and editor built into the application.
    Internal,
    /// A program named in the preferences, with its arguments.
    Program(String),
}

impl Opener {
    /// What a "Default file viewer" or "Default file editor" of the
    /// preferences means: empty for the system's choice, `internal` for
    /// the built-in one, anything else a program to run.
    #[must_use]
    pub fn of(setting: &str) -> Self {
        let setting = setting.trim();
        if setting.is_empty() {
            Self::System
        } else if setting.eq_ignore_ascii_case("internal") {
            Self::Internal
        } else {
            Self::Program(setting.to_owned())
        }
    }

    /// The program and the arguments that open `file`. `None` for the
    /// built-in viewer, which is no program. In a program of the
    /// preferences `%f` stands for the file; without it the file comes
    /// last. No shell is involved.
    #[must_use]
    pub fn command(&self, file: &Path) -> Option<(String, Vec<String>)> {
        let file = file.display().to_string();
        match self {
            Self::Internal => None,
            Self::System => Some(if cfg!(target_os = "windows") {
                // `start` is the shell's; its first quoted argument is a title.
                (
                    "cmd".to_owned(),
                    vec!["/C".to_owned(), "start".to_owned(), String::new(), file],
                )
            } else if cfg!(target_os = "macos") {
                ("open".to_owned(), vec![file])
            } else {
                ("xdg-open".to_owned(), vec![file])
            }),
            Self::Program(line) => {
                let mut parts = lightfxp_engine::runner::arguments(line, &file).into_iter();
                let program = parts.next()?;
                let mut arguments: Vec<String> = parts.collect();
                if !line.contains("%f") {
                    arguments.push(file);
                }
                Some((program, arguments))
            }
        }
    }

    /// Starts the program that opens `file`, and does not wait for it.
    /// The error names the program and says why it did not start.
    pub fn launch(&self, file: &Path) -> Result<(), String> {
        let Some((program, arguments)) = self.command(file) else {
            return Ok(());
        };
        Command::new(&program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|mut child| {
                // Waited for elsewhere, so that it does not linger once it ends.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            })
            .map_err(|error| format!("{program}: {error}"))
    }
}

/// Why a file of a site was fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// To be looked at.
    View,
    /// To be changed and sent back.
    Edit,
}

/// Where a fetched file stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditState {
    /// Being fetched from the site.
    Fetching,
    /// Open, and as it is on the site.
    Unchanged,
    /// Saved on this computer since it was fetched or last sent.
    Changed,
    /// Being sent to the site.
    Uploading,
    /// Sent to the site as it is here.
    Uploaded,
    /// Could not be fetched, opened or sent, with the reason.
    Failed(String),
}

/// A file of a site that was fetched to be viewed or edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// Tells this one from the others.
    pub id: u64,
    /// The pane whose site it came from.
    pub pane: PaneId,
    /// The name of that site.
    pub site: String,
    /// Where it is on the site, by its full path.
    pub remote: Vec<u8>,
    /// Where it is on this computer.
    pub local: PathBuf,
    /// Why it was fetched.
    pub purpose: Purpose,
    /// Where it stands.
    pub state: EditState,
    /// When the copy here was last changed, as of the moment it was
    /// fetched or last sent: a later change means it was saved again.
    pub seen: Option<SystemTime>,
    /// Whether what was on the site was already set aside under another
    /// name: that is done once, before the first upload.
    pub backed_up: bool,
}

impl Edit {
    /// The file's name, for show.
    #[must_use]
    pub fn name(&self) -> String {
        let name = self
            .remote
            .rsplit(|byte| *byte == b'/')
            .next()
            .unwrap_or(&self.remote);
        String::from_utf8_lossy(name).into_owned()
    }

    /// Whether the copy here was saved since it was fetched or last sent.
    #[must_use]
    pub fn saved_since(&self) -> bool {
        match (changed_at(&self.local), self.seen) {
            (Some(now), Some(seen)) => now != seen,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }
}

/// When a file was last changed, if it is there.
#[must_use]
pub fn changed_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .ok()
        .and_then(|about| about.modified().ok())
}

/// The folder files are kept in while viewed or edited: the one of the
/// preferences (`TmpVEPath`), or the system's temporary folder, with a
/// folder of this run's own inside.
#[must_use]
pub fn work_folder(setting: &str) -> PathBuf {
    let base = match setting.trim() {
        "" => std::env::temp_dir(),
        chosen => PathBuf::from(chosen),
    };
    base.join(format!("lightfxp-edit-{}", std::process::id()))
}

/// Where the file of an edit is kept: a folder of its own under the work
/// folder, so that two files of the same name never meet, and the name it
/// has on the site, made safe to be a file name here.
#[must_use]
pub fn local_copy(work: &Path, id: u64, remote: &[u8]) -> PathBuf {
    let name = remote.rsplit(|byte| *byte == b'/').next().unwrap_or(remote);
    let safe: String = String::from_utf8_lossy(name)
        .chars()
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let safe = if safe.trim_matches('.').is_empty() {
        "file".to_owned()
    } else {
        safe
    };
    work.join(id.to_string()).join(safe)
}

/// FlashFXP "Create a backup copy of original file on upload": the name
/// what is on the site is kept under, with the moment in it.
#[must_use]
pub fn backup_path(remote: &[u8], stamp: &str) -> Vec<u8> {
    let mut path = remote.to_vec();
    path.extend_from_slice(format!(".bak-{stamp}").as_bytes());
    path
}

/// What a text shown or edited in the built-in window may be at most.
pub const TEXT_LIMIT: u64 = 4 * 1024 * 1024;

/// What the built-in window does with a file: shows it, lets it be
/// changed, or says why it does neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    /// Text, as it is in the file.
    Plain(String),
    /// Not text: shown as well as it can be, never written back.
    NotText(String),
    /// Too large for the window.
    TooLarge,
    /// Could not be read, with the reason.
    Unreadable(String),
}

/// Reads a file for the built-in window.
#[must_use]
pub fn read_text(path: &Path) -> Text {
    match std::fs::metadata(path) {
        Ok(about) if about.len() > TEXT_LIMIT => return Text::TooLarge,
        Ok(_) => {}
        Err(error) => return Text::Unreadable(error.to_string()),
    }
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Text::Plain(text),
            // What is not a character is shown as a question mark: the
            // fonts have no sign of their own for it.
            Err(not_text) => {
                Text::NotText(String::from_utf8_lossy(not_text.as_bytes()).replace('\u{fffd}', "?"))
            }
        },
        Err(error) => Text::Unreadable(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preferences_say_what_opens_a_file() {
        assert_eq!(Opener::of(""), Opener::System);
        assert_eq!(Opener::of("   "), Opener::System);
        assert_eq!(Opener::of("internal"), Opener::Internal);
        assert_eq!(Opener::of(" Internal "), Opener::Internal);
        assert_eq!(
            Opener::of(" /usr/bin/nvim -R "),
            Opener::Program("/usr/bin/nvim -R".to_owned())
        );
    }

    #[test]
    fn a_program_gets_the_file_where_it_is_asked_for_or_last() {
        let file = Path::new("/tmp/work dir/read me.txt");
        let run = |line: &str| Opener::Program(line.to_owned()).command(file).unwrap();
        assert_eq!(
            run("gedit"),
            (
                "gedit".to_owned(),
                vec!["/tmp/work dir/read me.txt".to_owned()]
            )
        );
        assert_eq!(
            run("code --wait"),
            (
                "code".to_owned(),
                vec!["--wait".to_owned(), "/tmp/work dir/read me.txt".to_owned()]
            )
        );
        assert_eq!(
            run("\"/opt/my editor/bin/ed\" --file=%f --new-window"),
            (
                "/opt/my editor/bin/ed".to_owned(),
                vec![
                    "--file=/tmp/work dir/read me.txt".to_owned(),
                    "--new-window".to_owned()
                ]
            )
        );
        // The built-in window is no program; the system's opener is one.
        assert_eq!(Opener::Internal.command(file), None);
        let (program, arguments) = Opener::System.command(file).unwrap();
        assert!(!program.is_empty());
        assert_eq!(
            arguments.last().map(String::as_str),
            Some("/tmp/work dir/read me.txt")
        );
        // A program that is not there is said, with its name.
        let failed = Opener::Program("/no/such/program-anywhere".to_owned())
            .launch(file)
            .unwrap_err();
        assert!(
            failed.starts_with("/no/such/program-anywhere: "),
            "{failed}"
        );
        assert_eq!(Opener::Internal.launch(file), Ok(()));
    }

    #[test]
    fn each_file_is_kept_in_a_folder_of_its_own_under_a_safe_name() {
        let work = Path::new("/tmp/work");
        assert_eq!(
            local_copy(work, 7, b"/site/docs/notes.txt"),
            Path::new("/tmp/work/7/notes.txt")
        );
        // Two files of the same name never meet.
        assert_ne!(
            local_copy(work, 1, b"/a/readme"),
            local_copy(work, 2, b"/b/readme")
        );
        // What cannot be a file name everywhere is replaced.
        assert_eq!(
            local_copy(work, 3, b"/x/what?:<is>|this*"),
            Path::new("/tmp/work/3/what___is__this_")
        );
        assert_eq!(local_copy(work, 4, b"/x/.."), Path::new("/tmp/work/4/file"));
        assert_eq!(local_copy(work, 5, b"/x/"), Path::new("/tmp/work/5/file"));
        assert_eq!(
            local_copy(work, 6, b"plain"),
            Path::new("/tmp/work/6/plain")
        );

        assert!(
            work_folder("")
                .to_string_lossy()
                .ends_with(&format!("lightfxp-edit-{}", std::process::id()))
        );
        assert!(work_folder(" /var/edits ").starts_with("/var/edits"));
        assert_eq!(
            backup_path(b"/site/notes.txt", "20261130-101500"),
            b"/site/notes.txt.bak-20261130-101500"
        );
    }

    #[test]
    fn a_copy_saved_again_is_told_from_one_left_alone() {
        let folder =
            std::env::temp_dir().join(format!("lightfxp-edits-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("notes.txt");
        std::fs::write(&file, "as fetched").unwrap();
        let mut edit = Edit {
            id: 1,
            pane: PaneId::Right,
            site: "The box".to_owned(),
            remote: b"/docs/notes.txt".to_vec(),
            local: file.clone(),
            purpose: Purpose::Edit,
            state: EditState::Unchanged,
            seen: changed_at(&file),
            backed_up: false,
        };
        assert_eq!(edit.name(), "notes.txt");
        assert!(!edit.saved_since());
        // Saved at another moment: changed.
        let later = edit.seen.unwrap() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert!(edit.saved_since());
        edit.seen = changed_at(&file);
        assert!(!edit.saved_since());
        // Gone from this computer: nothing to send.
        std::fs::remove_file(&file).unwrap();
        assert!(!edit.saved_since());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_built_in_window_tells_text_from_what_it_must_not_write_back() {
        let folder =
            std::env::temp_dir().join(format!("lightfxp-text-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = folder.join("a.txt");
        std::fs::write(&text, "città\nline two\n").unwrap();
        assert_eq!(
            read_text(&text),
            Text::Plain("città\nline two\n".to_owned())
        );
        let binary = folder.join("b.bin");
        std::fs::write(&binary, [0xff, 0xfe, b'a']).unwrap();
        assert!(matches!(read_text(&binary), Text::NotText(shown) if shown.ends_with('a')));
        assert!(matches!(
            read_text(&folder.join("none")),
            Text::Unreadable(_)
        ));
        let large = folder.join("large");
        let file = std::fs::File::create(&large).unwrap();
        file.set_len(TEXT_LIMIT + 1).unwrap();
        assert_eq!(read_text(&large), Text::TooLarge);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
