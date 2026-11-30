// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Sounds": a sound file of the user's choosing for the things
//! that happen while nobody is looking at the window.
//!
//! The application only says which file is due; playing it is somebody
//! else's job. The real program gives that job to [`play`], on a thread of
//! its own. The tests never make a sound: they read what was due.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use lightfxp_config::settings::Sounds;

/// What can make a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    /// A pane is on a site.
    Connect,
    /// A pane left its site because it was told to.
    Disconnect,
    /// A pane lost its site.
    ConnectionLost,
    /// The queue came to its end.
    QueueComplete,
    /// Something could not be done.
    Error,
    /// A file to transfer is already there, and the user is asked.
    FileExists,
    /// A site was told that the program is still there.
    KeepAliveSent,
    /// An item of the queue failed.
    TransferError,
    /// A scheduled run began.
    ScheduleStart,
    /// A scheduled run was stopped because its time was up.
    ScheduleEnd,
    /// A search of a site finished.
    SearchCompleted,
    /// The space used on a site is known.
    SpaceCalculated,
    /// A file edited here is back on its site.
    EditUploaded,
}

impl Sound {
    /// Every one of them.
    pub const ALL: [Self; 13] = [
        Self::Connect,
        Self::Disconnect,
        Self::ConnectionLost,
        Self::QueueComplete,
        Self::Error,
        Self::FileExists,
        Self::KeepAliveSent,
        Self::TransferError,
        Self::ScheduleStart,
        Self::ScheduleEnd,
        Self::SearchCompleted,
        Self::SpaceCalculated,
        Self::EditUploaded,
    ];

    /// The file the preferences give this event: none while "Enable Sound
    /// Events" is off, or when the event was given no file.
    #[must_use]
    pub fn file(self, settings: &Sounds) -> Option<PathBuf> {
        if !settings.enabled {
            return None;
        }
        let chosen = match self {
            Self::Connect => &settings.connect,
            Self::Disconnect => &settings.disconnect,
            Self::ConnectionLost => &settings.connection_lost,
            Self::QueueComplete => &settings.queue_complete,
            Self::Error => &settings.error,
            Self::FileExists => &settings.file_exists,
            Self::KeepAliveSent => &settings.keep_alive_sent,
            Self::TransferError => &settings.transfer_error,
            Self::ScheduleStart => &settings.schedule_start,
            Self::ScheduleEnd => &settings.schedule_end,
            Self::SearchCompleted => &settings.search_completed,
            Self::SpaceCalculated => &settings.space_calculated,
            Self::EditUploaded => &settings.edit_uploaded,
        }
        .trim();
        (!chosen.is_empty()).then(|| PathBuf::from(chosen))
    }
}

/// Where the application says which files are due. Without a listener,
/// which is how every test and the demonstration run, nothing is kept.
#[derive(Debug, Default)]
pub struct Bell {
    due: Option<Sender<PathBuf>>,
}

impl Bell {
    /// Starts handing the files that are due to whoever holds the other
    /// end.
    pub fn listen(&mut self) -> Receiver<PathBuf> {
        let (due, listener) = channel();
        self.due = Some(due);
        listener
    }

    /// The sound of an event is due, if the preferences give it one.
    pub fn ring(&mut self, sound: Sound, settings: &Sounds) {
        let (Some(due), Some(file)) = (&self.due, sound.file(settings)) else {
            return;
        };
        // A listener that went away is not asked again.
        if due.send(file).is_err() {
            self.due = None;
        }
    }
}

/// Plays each file as it becomes due, until the application is gone. The
/// device is opened at the first sound, so a program that never makes one
/// never touches it; a file or a device that cannot be played is passed
/// over in silence, which is all a sound that fails can do.
pub fn play(due: &Receiver<PathBuf>) {
    let mut device = None;
    // What is still sounding: dropping a player would cut its sound off.
    let mut sounding: Vec<rodio::Player> = Vec::new();
    while let Ok(file) = due.recv() {
        sounding.retain(|player| !player.empty());
        if device.is_none() {
            device = rodio::DeviceSinkBuilder::open_default_sink()
                .map(|mut sink| {
                    sink.log_on_drop(false);
                    sink
                })
                .ok();
        }
        let (Some(sink), Ok(opened)) = (&device, std::fs::File::open(&file)) else {
            continue;
        };
        if let Ok(player) = rodio::play(sink.mixer(), std::io::BufReader::new(opened)) {
            sounding.push(player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_sounds_only_with_sounds_on_and_a_file_of_its_own() {
        let mut settings = Sounds {
            connect: "/sounds/connect.wav".to_owned(),
            queue_complete: "  /sounds/done.wav  ".to_owned(),
            error: "   ".to_owned(),
            ..Sounds::default()
        };
        // Off: nothing, whatever files are set.
        for sound in Sound::ALL {
            assert_eq!(sound.file(&settings), None, "{sound:?}");
        }
        settings.enabled = true;
        assert_eq!(
            Sound::Connect.file(&settings),
            Some(PathBuf::from("/sounds/connect.wav"))
        );
        assert_eq!(
            Sound::QueueComplete.file(&settings),
            Some(PathBuf::from("/sounds/done.wav")),
            "spaces around the name are not part of it"
        );
        assert_eq!(Sound::Error.file(&settings), None, "blank is no file");
        assert_eq!(Sound::Disconnect.file(&settings), None);
    }

    #[test]
    fn every_event_has_its_own_setting() {
        let settings = Sounds {
            enabled: true,
            connect: "connect".to_owned(),
            disconnect: "disconnect".to_owned(),
            connection_lost: "connection_lost".to_owned(),
            queue_complete: "queue_complete".to_owned(),
            error: "error".to_owned(),
            file_exists: "file_exists".to_owned(),
            keep_alive_sent: "keep_alive_sent".to_owned(),
            transfer_error: "transfer_error".to_owned(),
            schedule_start: "schedule_start".to_owned(),
            schedule_end: "schedule_end".to_owned(),
            search_completed: "search_completed".to_owned(),
            space_calculated: "space_calculated".to_owned(),
            edit_uploaded: "edit_uploaded".to_owned(),
        };
        let files: Vec<PathBuf> = Sound::ALL
            .iter()
            .map(|sound| sound.file(&settings).unwrap())
            .collect();
        for (index, file) in files.iter().enumerate() {
            assert!(!files[..index].contains(file), "{file:?} twice");
        }
        assert_eq!(files.len(), 13);
    }

    #[test]
    fn what_is_due_reaches_a_listener_and_nobody_else() {
        let settings = Sounds {
            enabled: true,
            connect: "c.wav".to_owned(),
            ..Sounds::default()
        };
        // Nobody listening: nothing happens, nothing piles up.
        let mut bell = Bell::default();
        bell.ring(Sound::Connect, &settings);

        let listener = bell.listen();
        bell.ring(Sound::Connect, &settings);
        bell.ring(Sound::Disconnect, &settings);
        bell.ring(Sound::Connect, &Sounds::default());
        assert_eq!(listener.try_recv().ok(), Some(PathBuf::from("c.wav")));
        assert!(listener.try_recv().is_err(), "one sound was due, not three");

        // The listener gone: ringing goes on without it.
        drop(listener);
        bell.ring(Sound::Connect, &settings);
        bell.ring(Sound::Connect, &settings);
    }

    /// A WAV file of silence: 16 bits, one channel, a twentieth of a second.
    fn silence() -> Vec<u8> {
        let samples = 400u32;
        let (rate, bytes) = (8000u32, samples * 2);
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&bytes.to_le_bytes());
        wav.resize(wav.len() + bytes as usize, 0);
        wav
    }

    #[test]
    #[ignore = "opens the sound device of whoever runs it (and plays silence)"]
    fn the_real_player_takes_a_file_a_missing_one_and_one_that_is_no_sound() {
        let folder = tempfile::tempdir().unwrap();
        let good = folder.path().join("silence.wav");
        let bad = folder.path().join("not-a-sound.wav");
        std::fs::write(&good, silence()).unwrap();
        std::fs::write(&bad, b"this is text").unwrap();
        let (due, listener) = channel();
        let player = std::thread::spawn(move || play(&listener));
        for file in [good.clone(), folder.path().join("missing.wav"), bad, good] {
            due.send(file).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        // The application gone, the player ends.
        drop(due);
        player.join().unwrap();
    }
}
