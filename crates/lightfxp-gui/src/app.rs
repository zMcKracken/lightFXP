// SPDX-License-Identifier: GPL-3.0-or-later

//! The main window: menu, toolbar, two file panes, queue, log, status bar.

use std::collections::{BTreeSet, HashMap};

use eframe::egui::{self, Align, Layout, RichText};
use lightfxp_config::choices::{ConnectionType, FileAction, LoginType, OnComplete, ProxyChoice};
use lightfxp_config::{Site, SiteEntry, Store};
use lightfxp_engine::service::{
    Event, ItemState, LogKind as EngineLogKind, PaneId, PaneSecurity, Request, TransferKind,
};
use lightfxp_engine::{Answer, ConnectionSpec, Credentials, LegacyTls, SpecError};
use lightfxp_net::Fingerprint;

use crate::edits::{self, Edit, EditState, Opener, Purpose};
use crate::i18n::{I18n, Language};
use crate::live::{self, Live};
use crate::logfile::{Activity, Fate, SessionLog};
use crate::model::{
    self, FileKind, LogKind, LogLine, LogSide, Pane, QueueItem, QueueKind, QueueState, Security,
    TransferMode,
};
use crate::profile::{Profile, VaultState};
use crate::theme::{self, Palette, Theme};
use crate::ui::edits::{EditsAction, TextAction, TextWindow};
use crate::ui::file_pane::{Look, Marks, PaneAction, SiteChoice};
use crate::ui::icons::{self, Icon};
use crate::ui::preferences::{self, Preferences};
use crate::ui::queue::{QueueAction, Shift};
use crate::ui::queue_files::{
    self, LoadQueueWindow, QueueFilesAction, RestoreAnswer, SaveQueueWindow,
};
use crate::ui::schedule::{self, ScheduleAction, ScheduleWindow};
use crate::ui::search::{self, Ended, SearchAction, SearchWindow};
use crate::ui::site_manager::{Outcome, SiteManager};
use crate::ui::space::{self, SpaceAction, SpaceWindow};
use crate::ui::{file_pane, log, queue, site_manager};
use crate::url::UrlBase;
use crate::{demo, format};

/// FlashFXP "Show confirmation": how long the countdown before the ending
/// of a queue lasts.
const COMPLETION_COUNTDOWN: std::time::Duration = std::time::Duration::from_secs(15);

/// The log never keeps fewer lines than this, whatever the preferences say.
const LOG_FLOOR: usize = 100;

/// The time of day as this computer's clock has it, as `HH:MM:SS`: what
/// the lines of the status window carry. (The log files keep UTC, and say so.)
fn clock() -> String {
    jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string()
}

/// Where a local pane starts: the folder shown last, if FlashFXP's "Use
/// last working folder" is on and there is one; else the "Default download
/// folder"; else the person's own folder.
fn starting_folder(profile: &Profile) -> std::path::PathBuf {
    let general = &profile.settings.general;
    let last = general
        .use_last_working_folder
        .then_some(profile.remembered.local_folder.as_str());
    [last, Some(general.default_download_folder.trim())]
        .into_iter()
        .flatten()
        .filter(|folder| !folder.is_empty())
        .map(std::path::PathBuf::from)
        .find(|folder| folder.is_dir())
        .unwrap_or_else(live::home_directory)
}

/// Who made this.
const AUTHOR: &str = "Cesare Vairetti";
/// The year of the copyright notice.
const COPYRIGHT_YEAR: &str = "2026";
/// The icon of the window, on which what the program is doing is marked.
const WINDOW_ICON: &[u8] = include_bytes!("../../../assets/icon-64.png");
/// The logo for a light background, and the one for a dark background.
const LOGO: &[u8] = include_bytes!("../../../assets/logo.png");
const LOGO_DARK: &[u8] = include_bytes!("../../../assets/logo-dark.png");

/// A certificate the user is being asked about.
struct CertificatePrompt {
    pane: PaneId,
    spec: Box<ConnectionSpec>,
    host: String,
    fingerprint: Fingerprint,
    reason: String,
}

/// A site with nothing but outdated encryption the user is being asked about.
struct EncryptionPrompt {
    pane: PaneId,
    spec: Box<ConnectionSpec>,
    host: String,
    reason: String,
}

/// An SSH host key the user is being told about.
struct HostKeyPrompt {
    pane: PaneId,
    spec: Box<ConnectionSpec>,
    host: String,
    algorithm: String,
    fingerprint: String,
    /// Another key was accepted for the site before: not a question.
    changed: bool,
}

/// The master password being asked for, to unlock the vault or create it.
#[derive(Default)]
struct VaultPrompt {
    password: String,
    repeat: String,
    error: Option<String>,
    /// Leave the master password with the system's credential store.
    remember: bool,
    /// A connection waiting for the vault.
    then: Option<(PaneId, String)>,
}

/// What to do about a file that already exists, being asked.
struct AskPrompt {
    name: String,
    source: Option<u64>,
    target: Option<u64>,
    timeout_seconds: u32,
}

fn queue_state(state: ItemState) -> QueueState {
    match state {
        ItemState::Waiting => QueueState::Pending,
        ItemState::Active => QueueState::Active {
            progress: 0.0,
            existing: 0.0,
            bytes_per_second: 0,
        },
        ItemState::Done => QueueState::Done,
        ItemState::Skipped(reason) => QueueState::Skipped(reason),
        ItemState::Failed(reason) => QueueState::Failed(reason),
    }
}

/// A site's password being asked for at connect time.
struct PasswordPrompt {
    pane: PaneId,
    site: String,
    name: String,
    user: String,
    ask_user: bool,
    password: String,
}

/// Something about the files of a pane that is being asked first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePrompt {
    /// Whether to delete these entries.
    Delete {
        /// The pane.
        pane: PaneId,
        /// The names as the listing has them, and as shown.
        names: Vec<(Vec<u8>, String)>,
    },
    /// The new name of an entry.
    Rename {
        /// The pane.
        pane: PaneId,
        /// The name as the listing has it.
        from: Vec<u8>,
        /// What is being typed.
        to: String,
    },
    /// The name of a new folder.
    NewFolder {
        /// The pane.
        pane: PaneId,
        /// What is being typed.
        name: String,
    },
}

/// The folder the copies of files fetched to be viewed or edited are kept
/// in. They do not outlive the run: the folder goes when this does, with
/// all that is in it.
#[derive(Debug, Default)]
struct WorkFolder(Option<std::path::PathBuf>);

impl Drop for WorkFolder {
    fn drop(&mut self) {
        if let Some(folder) = &self.0 {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Something about the queue that is being asked first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueuePrompt {
    /// Whether to remove these items.
    Remove(Vec<u64>),
    /// Whether to empty the queue.
    Clear,
}

/// The password of a proxy whose profile says to ask for it.
struct ProxyPrompt {
    pane: PaneId,
    site: String,
    credentials: Credentials,
    proxy: String,
    password: String,
}

/// A custom command that asks something before it runs.
struct CommandPrompt {
    index: usize,
    name: String,
    questions: Vec<String>,
    answers: Vec<String>,
}

/// The key manager: what is being typed in it, and what it has to say.
#[derive(Default)]
struct KeyManager {
    name: String,
    kind: usize,
    file: String,
    passphrase: String,
    message: Option<String>,
    /// The key whose public half is shown, and that half.
    public: Option<(String, String)>,
}

/// The import from FlashFXP: where from, what was found, what was done.
#[derive(Default)]
struct ImportWindow {
    folder: String,
    found: Option<lightfxp_import::Found>,
    /// What to tell the user, line by line.
    report: Vec<String>,
}

/// The application state shown by the main window.
pub struct App {
    /// Translations and the current language.
    pub i18n: I18n,
    /// Dark or light.
    pub theme: Theme,
    /// Left file pane.
    pub left: Pane,
    /// Right file pane.
    pub right: Pane,
    /// Transfer queue.
    pub queue: Vec<QueueItem>,
    /// Status log.
    pub log: Vec<LogLine>,
    /// Contents of the quick-connect box.
    pub quick_connect: String,
    /// Contents of the password box next to it.
    pub password: String,
    /// Session transfer mode.
    pub transfer_mode: TransferMode,
    /// The Site Manager window.
    pub site_manager: SiteManager,
    /// The Preferences window.
    pub preferences: Preferences,
    /// Preferences, sites and secrets.
    pub profile: Profile,
    /// The pane toolbar commands apply to.
    pub active: PaneId,
    /// The engine, absent in demo mode.
    live: Option<Live>,
    /// Certificates the user approved during this run.
    trusted: Vec<Fingerprint>,
    certificate: Option<CertificatePrompt>,
    host_key: Option<HostKeyPrompt>,
    encryption: Option<EncryptionPrompt>,
    /// FlashFXP "Tools > Server File Search", when its window is open.
    pub search: Option<SearchWindow>,
    /// FlashFXP "Tools > Calculate Server Space Used", when its window is open.
    pub space: Option<SpaceWindow>,
    /// The files of sites fetched to be viewed or edited.
    pub edits: Vec<Edit>,
    next_edit: u64,
    work_folder: WorkFolder,
    /// Whether the window that lists them is open.
    pub edits_open: bool,
    /// The edited file whose saved copy is being asked about.
    edit_question: Option<u64>,
    /// When the copies being edited were last looked at for changes.
    edits_looked_at: Option<std::time::Instant>,
    /// The built-in viewer and editor windows.
    pub texts: Vec<TextWindow>,
    /// FlashFXP "Queue > Schedule At..", when its window is open.
    pub schedule_window: Option<ScheduleWindow>,
    /// The schedule the engine is waiting on, if any.
    pub scheduled: Option<lightfxp_engine::Schedule>,
    /// What may be done to the system at the end of a queue: nothing,
    /// until [`Self::allow_power_actions`] says otherwise.
    power: fn(OnComplete) -> Result<(), String>,
    /// The ending waiting to be carried out, and when it will be.
    completion: Option<(OnComplete, std::time::Instant)>,
    /// When the queue was started, for the caption.
    queue_started: Option<std::time::Instant>,
    /// What the window was last told to be called.
    caption_shown: String,
    /// The size of ordinary text last set, when the preferences set one.
    text_size_applied: Option<f32>,
    /// Where the two panes were drawn, left then right.
    pane_areas: [egui::Rect; 2],
    /// Which view of the status window is shown.
    pub log_view: model::LogView,
    /// The panes a connection is being made for, left then right.
    connecting: [bool; 2],
    /// Whether [`App::background`] already ran for the frame about to be
    /// drawn: the windowing does that before it asks for a drawing.
    background_ran: bool,
    /// FlashFXP "Updates": what fetches the list of releases, from where,
    /// and what opens the page of a new one. Only the real program has
    /// these.
    update_means: Option<crate::updates::Means>,
    /// A check on its way: where its verdict will arrive, and whether a
    /// person asked for it.
    update_check: Option<(std::sync::mpsc::Receiver<crate::updates::Verdict>, bool)>,
    /// What the window about updates says, while it is open.
    pub update_notice: Option<UpdateNotice>,
    /// Help > Guide: the topics and every option explained.
    pub help: crate::ui::help::HelpWindow,
    /// Whether the engine was given the system's bin to delete into.
    has_bin: bool,
    /// FlashFXP "Sounds": where the sound files that are due go.
    bell: crate::sounds::Bell,
    /// FlashFXP "Minimize to system tray": what puts an icon in the
    /// tray, where the window is, and how the icon was last shown.
    tray: Option<Box<dyn crate::tray::Driver>>,
    minimizer: crate::tray::Minimizer,
    tray_shown: Option<crate::tray::Look>,
    /// FlashFXP "URL Clipboard Monitor": where the addresses copied on
    /// this computer arrive, once something feeds it.
    clipboard: Option<crate::clipboard::Watch>,
    /// Whether the monitor is on now: the Tools menu turns it on and off.
    pub clipboard_on: bool,
    /// The setting the monitor was last made to follow.
    clipboard_setting: lightfxp_config::choices::ClipboardMonitor,
    /// The file of an address copied, still to be taken once its pane
    /// shows the folder it is in.
    copied_file: Option<CopiedFile>,
    /// An address copied that needs a pane which shows another site: the
    /// pane, and the address, asked about first.
    pub clipboard_question: Option<(PaneId, String)>,
    /// What the icon of the window last showed, once it was given one.
    icon_shown: Option<crate::icon::Shown>,
    /// FlashFXP "Transfer Graph": the speed over the last minutes.
    pub speed_graph: crate::graph::SpeedGraph,
    /// When the speed was last read for the graph.
    graph_read_at: Option<std::time::Instant>,
    /// FlashFXP "Activate window on connect": to do at the next frame.
    focus_pending: bool,
    /// What a site said at login, while it is shown in a window: the
    /// site's name and the text.
    pub login_message: Option<(String, String)>,
    /// FlashFXP "Save Queue", while it asks for a name.
    pub save_queue: Option<SaveQueueWindow>,
    /// FlashFXP "Load Queue", while it lists the saved queues.
    pub load_queue: Option<LoadQueueWindow>,
    /// The queue left from the last run, while it is being asked about:
    /// its text, how many items it has, and whether throwing it away is
    /// being confirmed.
    queue_restore: Option<(String, usize, bool)>,
    /// Since when the window waits, before closing, for the queue to be saved.
    leaving: Option<std::time::Instant>,
    /// The queue was saved for the exit in progress.
    saved_for_exit: bool,
    /// The items selected in the queue, by their identifier.
    pub queue_selected: BTreeSet<u64>,
    queue_prompt: Option<QueuePrompt>,
    /// What the addresses of the files in each pane start with.
    url_bases: [Option<UrlBase>; 2],
    /// Text waiting to go to the clipboard at the next frame.
    to_clipboard: Option<String>,
    /// Whether the window that says what this program is is open.
    pub about_open: bool,
    /// The logo shown there, with the theme it was made for.
    about_logo: Option<(Theme, egui::TextureHandle)>,
    file_prompt: Option<FilePrompt>,
    import: Option<ImportWindow>,
    key_manager: Option<KeyManager>,
    command_prompt: Option<CommandPrompt>,
    /// FlashFXP "Synchronized Browsing": entering a folder, or leaving one,
    /// in one pane does the same in the other.
    pub synchronized_browsing: bool,
    /// The custom commands being edited, when their window is open.
    commands_editor: Option<Vec<lightfxp_config::CustomCommand>>,
    /// FlashFXP "Logging": the files of this session, and the settings
    /// they were started with.
    session_log: Option<(lightfxp_config::settings::Logging, SessionLog)>,
    /// What the queue is working on, to file the dialogue under.
    logged_activity: Activity,
    /// What is typed in the raw command line.
    pub raw_command: String,
    vault_prompt: Option<VaultPrompt>,
    password_prompt: Option<PasswordPrompt>,
    ask: Option<AskPrompt>,
    /// Whether the engine is working through the queue.
    pub queue_running: bool,
    quit_when_possible: bool,
    /// Why closing the window is being asked about, when it is.
    exit_question: Option<&'static str>,
    /// The window may close without another question.
    exit_confirmed: bool,
    /// FlashFXP "Flash window on transfer complete": to do at the next frame.
    flash_pending: bool,
    /// Passwords typed at connect time, kept until the application closes.
    session_passwords: HashMap<String, String>,
    /// Proxy passwords typed during this run, by the name of the profile.
    session_proxy_passwords: HashMap<String, String>,
    proxy_prompt: Option<ProxyPrompt>,
    /// The latest message for the status bar.
    notice: Option<String>,
    theme_installed: bool,
}

impl App {
    /// The application filled with canned data: two connected sites in the
    /// middle of a site-to-site transfer.
    #[must_use]
    pub fn demo(language: Language) -> Self {
        Self {
            i18n: I18n::new(language),
            theme: Theme::Dark,
            left: demo::left_pane(),
            right: demo::right_pane(),
            queue: demo::queue(),
            log: demo::log(),
            quick_connect: String::new(),
            password: String::new(),
            transfer_mode: TransferMode::Auto,
            site_manager: SiteManager::new(),
            preferences: Preferences::default(),
            profile: demo::profile(),
            active: PaneId::Left,
            live: None,
            trusted: Vec::new(),
            certificate: None,
            host_key: None,
            encryption: None,
            search: None,
            space: None,
            edits: Vec::new(),
            next_edit: 1,
            work_folder: WorkFolder::default(),
            edits_open: false,
            edit_question: None,
            edits_looked_at: None,
            texts: Vec::new(),
            schedule_window: None,
            scheduled: None,
            power: crate::power::refuse,
            completion: None,
            queue_started: None,
            caption_shown: String::new(),
            text_size_applied: None,
            pane_areas: [egui::Rect::NOTHING; 2],
            log_view: model::LogView::Session,
            connecting: [false; 2],
            background_ran: false,
            update_means: None,
            update_check: None,
            update_notice: None,
            help: crate::ui::help::HelpWindow::default(),
            has_bin: false,
            bell: crate::sounds::Bell::default(),
            tray: None,
            minimizer: crate::tray::Minimizer::default(),
            tray_shown: None,
            clipboard: None,
            // The demonstration watches nothing.
            clipboard_on: false,
            clipboard_setting: lightfxp_config::choices::ClipboardMonitor::Off,
            copied_file: None,
            clipboard_question: None,
            icon_shown: None,
            speed_graph: crate::graph::SpeedGraph::default(),
            graph_read_at: None,
            focus_pending: false,
            login_message: None,
            save_queue: None,
            load_queue: None,
            queue_restore: None,
            leaving: None,
            saved_for_exit: false,
            queue_selected: BTreeSet::new(),
            queue_prompt: None,
            url_bases: [None, None],
            to_clipboard: None,
            about_open: false,
            about_logo: None,
            file_prompt: None,
            import: None,
            key_manager: None,
            command_prompt: None,
            synchronized_browsing: false,
            commands_editor: None,
            session_log: None,
            logged_activity: Activity::Session,
            raw_command: String::new(),
            vault_prompt: None,
            password_prompt: None,
            ask: None,
            queue_running: false,
            quit_when_possible: false,
            exit_question: None,
            exit_confirmed: false,
            flash_pending: false,
            session_passwords: HashMap::new(),
            session_proxy_passwords: HashMap::new(),
            proxy_prompt: None,
            notice: None,
            theme_installed: false,
        }
    }

    /// The application connected to a running engine, remembering nothing
    /// between runs.
    #[must_use]
    pub fn live(language: Language, live: Live) -> Self {
        Self::with_profile(language, live, Profile::in_memory())
    }

    /// The application connected to a running engine: the left pane shows the
    /// user's home directory, the right one waits for a site.
    #[must_use]
    pub fn with_profile(language: Language, live: Live, profile: Profile) -> Self {
        let empty = |security| Pane {
            title: String::new(),
            security,
            path: String::new(),
            rows: Vec::new(),
            selected: BTreeSet::new(),
            show_hidden: false,
            tree: crate::tree::FolderTree::default(),
            sort: model::PaneSort::default(),
        };
        live.send(Request::OpenLocal {
            pane: PaneId::Left,
            path: starting_folder(&profile),
        });
        let mut app = Self {
            left: empty(Security::Local),
            right: empty(Security::Offline),
            queue: Vec::new(),
            log: Vec::new(),
            site_manager: SiteManager::new(),
            preferences: Preferences::default(),
            profile,
            active: PaneId::Right,
            live: Some(live),
            ..Self::demo(language)
        };
        // FlashFXP "Open Site Manager on Startup".
        app.site_manager.open = app.profile.settings.behaviour.open_site_manager_on_startup;
        app.apply_settings();
        app.restore_queue();
        // FlashFXP "URL Clipboard Monitor": off, on, or as it was left.
        app.clipboard_setting = app.profile.settings.actions.clipboard_monitor;
        app.clipboard_on = clipboard_at_start(&app.profile);
        // FlashFXP "Start with Error/Transfer Status".
        if app.profile.settings.behaviour.start_with_transfer_status {
            app.log_view = model::LogView::Transfers;
        }
        app
    }

    /// Where the queue is saved as it changes.
    fn queue_file(&self) -> Option<std::path::PathBuf> {
        self.profile
            .store()
            .map(|store| store.folder().join("queue.toml"))
    }

    /// What the status bar is saying about something that went wrong.
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Asks for a fresh listing of a pane.
    pub fn refresh(&mut self, pane: PaneId) {
        self.send(Request::Refresh { pane });
    }

    /// What the panes need before they are drawn: each is told whether
    /// its menu marks "Show hidden files", and the stored sites are
    /// returned as the menu that connects a pane lists them.
    fn prepare_panes(&mut self) -> Vec<SiteChoice> {
        for pane in PaneId::BOTH {
            let local = self.pane_mut(pane).security == Security::Local;
            self.pane_mut(pane).show_hidden = self.shows_hidden(local);
        }
        self.profile
            .book
            .sites
            .iter()
            .map(|site| SiteChoice {
                id: site.id.clone(),
                name: site.name.clone(),
                group: site.group.join(" / "),
            })
            .collect()
    }

    /// Whether hidden files (names that start with a dot) are shown in
    /// the lists of this computer, or in those of sites.
    #[must_use]
    pub fn shows_hidden(&self, local: bool) -> bool {
        let browser = &self.profile.settings.file_browser;
        if local {
            browser.show_hidden_local
        } else {
            browser.show_hidden_remote
        }
    }

    /// Shows hidden files in lists of the kind `pane` shows, or stops
    /// showing them: the choice is kept in the preferences, and the lists
    /// on screen follow at once.
    pub fn toggle_hidden(&mut self, pane: PaneId) {
        let local = self.pane_mut(pane).security == Security::Local;
        let browser = &mut self.profile.settings.file_browser;
        if local {
            browser.show_hidden_local = !browser.show_hidden_local;
        } else {
            browser.show_hidden_remote = !browser.show_hidden_remote;
        }
        if let Err(error) = self.profile.save_settings() {
            self.notice = Some(error.to_string());
        }
        self.apply_settings();
        for each in PaneId::BOTH {
            let security = &self.pane_mut(each).security;
            if *security != Security::Offline && (*security == Security::Local) == local {
                self.send(Request::Refresh { pane: each });
            }
        }
    }

    /// The colours in use: the theme's, with those chosen in the preferences.
    #[must_use]
    pub fn palette(&self) -> Palette {
        let settings = &self.profile.settings;
        self.theme
            .palette()
            .with_preferences(&settings.colours, &settings.filters.skipped_colour)
    }

    /// What marks names in the file lists: FlashFXP's "Highlights", and
    /// the skip list when it is in use.
    #[must_use]
    pub fn marks(&self) -> Marks {
        let filters = &self.profile.settings.filters;
        Marks {
            highlights: if filters.highlights_enabled {
                filters
                    .highlights
                    .iter()
                    .filter_map(|highlight| {
                        Some((
                            highlight.mask.clone(),
                            theme::parse_colour(&highlight.colour)?,
                        ))
                    })
                    .collect()
            } else {
                Vec::new()
            },
            skiplist: if filters.skiplist_enabled {
                filters.skiplist.clone()
            } else {
                Vec::new()
            },
        }
    }

    /// How sizes and speeds are written, as the preferences say.
    #[must_use]
    pub fn display(&self) -> format::Display {
        let interface = &self.profile.settings.interface;
        format::Display {
            size: interface.size_format,
            speed: interface.speed_format,
        }
    }

    /// How the file list of a local or a remote pane is ordered.
    #[must_use]
    pub fn sorting(&self, local: bool) -> model::Sorting {
        let browser = &self.profile.settings.file_browser;
        let (column, descending) = if local {
            (browser.sort_local, browser.sort_local_descending)
        } else {
            (browser.sort_remote, browser.sort_remote_descending)
        };
        model::Sorting {
            column,
            descending,
            folders_first: browser.folders_first,
            links_after_folders: browser.links_after_folders,
        }
    }

    /// How the list of a pane is ordered now: as the preferences say for
    /// its kind, or by the column whose heading was clicked there.
    pub fn sorting_of(&mut self, pane: PaneId) -> model::Sorting {
        let local = self.pane_mut(pane).security == Security::Local;
        let usual = self.sorting(local);
        let view = self.pane_mut(pane);
        view.sort.follow((usual.column, usual.descending));
        let (column, descending) = view.sort.shown();
        model::Sorting {
            column,
            descending,
            ..usual
        }
    }

    /// The heading of a column of a pane was clicked: its list is ordered
    /// by that column, or turned round if it was already. It stays so, in
    /// that pane, until the default order is changed in the preferences.
    pub fn sort_by(&mut self, pane: PaneId, column: lightfxp_config::choices::SortColumn) {
        // First what the preferences say now, so that the click counts
        // from what is on screen.
        let _ = self.sorting_of(pane);
        self.pane_mut(pane).sort.clicked(column);
        let sorting = self.sorting_of(pane);
        self.pane_mut(pane).resort(sorting);
    }

    /// Opens the Preferences window on the settings in use.
    pub fn open_preferences(&mut self) {
        self.preferences.open_with(&self.profile.settings);
    }

    /// Makes the whole application follow the preferences just saved: the
    /// engine, the language, the theme.
    pub fn settings_changed(&mut self) {
        use lightfxp_config::choices::ThemeChoice;
        if let Some(language) = Language::from_code(&self.profile.settings.general.language) {
            self.i18n.set_language(language);
        }
        match self.profile.settings.interface.theme {
            ThemeChoice::Dark => self.theme = Theme::Dark,
            ThemeChoice::Light => self.theme = Theme::Light,
            ThemeChoice::System => {}
        }
        // The lists on screen follow the new order at once.
        for pane in PaneId::BOTH {
            let sorting = self.sorting_of(pane);
            self.pane_mut(pane).resort(sorting);
        }
        self.apply_settings();
    }

    /// Starts, stops or restarts the log files as the preferences say. The
    /// files of a session are kept while its settings stay the same.
    fn follow_logging_settings(&mut self) {
        let wanted = self.profile.settings.logging.clone();
        if self
            .session_log
            .as_ref()
            .is_some_and(|(with, _)| *with == wanted)
        {
            return;
        }
        // FlashFXP "Log Folder", or the one next to the settings.
        let folder = if wanted.folder.trim().is_empty() {
            self.profile.store().map(Store::logs_folder)
        } else {
            Some(std::path::PathBuf::from(wanted.folder.trim()))
        };
        self.session_log = folder
            .and_then(|folder| SessionLog::start(&wanted, &folder))
            .map(|files| (wanted, files));
    }

    /// Where this session's dialogue is being written, if it is.
    #[must_use]
    pub fn session_log_path(&self) -> Option<&std::path::Path> {
        self.session_log
            .as_ref()
            .map(|(_, files)| files.session_path())
    }

    /// Notes in the log files how a queue item ended, and what the queue
    /// moved on to.
    fn log_item_state(&mut self, id: u64, state: &ItemState) {
        let Some(item) = self.queue.iter().find(|item| item.id == id) else {
            return;
        };
        let activity = match item.kind {
            QueueKind::Upload => Activity::Upload,
            QueueKind::Download => Activity::Download,
            QueueKind::SiteToSite => Activity::SiteToSite,
            QueueKind::Action | QueueKind::Copy => Activity::Session,
        };
        let name = format!("{}  {} -> {}", item.name, item.source, item.target);
        let folder = item.folder;
        let ended = match state {
            ItemState::Active => {
                self.logged_activity = activity;
                return;
            }
            ItemState::Waiting => {
                self.logged_activity = Activity::Session;
                return;
            }
            ItemState::Done => (Fate::Successful, String::new()),
            ItemState::Skipped(reason) => (Fate::Skipped, reason.clone()),
            ItemState::Failed(reason) => (Fate::Failed, reason.clone()),
        };
        self.logged_activity = Activity::Session;
        // A folder that was opened into its contents is not a transfer.
        if folder && ended.0 == Fate::Successful {
            return;
        }
        if let Some((_, files)) = &mut self.session_log {
            files.transfer(ended.0, &name, &ended.1);
        }
    }

    /// Tells the engine the preferences. Call after changing them.
    pub fn apply_settings(&mut self) {
        self.follow_logging_settings();
        self.transfer_mode = match self.profile.settings.transfer.mode {
            lightfxp_config::choices::TransferMode::Auto => TransferMode::Auto,
            lightfxp_config::choices::TransferMode::Binary => TransferMode::Binary,
            lightfxp_config::choices::TransferMode::Ascii => TransferMode::Ascii,
        };
        self.send(Request::Configure {
            settings: Box::new(self.profile.settings.clone()),
            autosave: self.queue_file(),
        });
    }

    /// Puts back in the queue what an earlier run left unfinished, or asks
    /// first, as FlashFXP's "Display restore queue dialog on startup"
    /// says. Nothing starts by itself: the sites have to be connected first.
    fn restore_queue(&mut self) {
        let Some(path) = self.queue_file() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let count = lightfxp_engine::Queue::from_toml(&text).map_or(0, |queue| queue.items().len());
        if count == 0 {
            return;
        }
        if self.profile.settings.general.restore_queue_dialog {
            self.queue_restore = Some((text, count, false));
        } else {
            self.send(Request::LoadQueue { text });
        }
    }

    /// How many items the queue left from the last run has, while what to
    /// do with it is being asked.
    #[must_use]
    pub fn queue_restore(&self) -> Option<usize> {
        self.queue_restore.as_ref().map(|(_, count, _)| *count)
    }

    /// Answers the question about the queue left from the last run.
    /// Throwing it away is asked about once more if FlashFXP's "Delete
    /// queue in the restore queue" confirmation is on.
    pub fn answer_queue_restore(&mut self, answer: RestoreAnswer) {
        let Some((text, count, confirming)) = self.queue_restore.take() else {
            return;
        };
        let confirm = self.profile.settings.confirmations.delete_saved_queue;
        match (answer, confirming) {
            (RestoreAnswer::Restore, _) => self.send(Request::LoadQueue { text }),
            (RestoreAnswer::Delete, false) if confirm => {
                self.queue_restore = Some((text, count, true));
            }
            (RestoreAnswer::Delete, _) => {
                if let Some(path) = self.queue_file() {
                    let _ = std::fs::remove_file(path);
                }
            }
            // Not thrown away after all: back to the question.
            (RestoreAnswer::Later, true) => self.queue_restore = Some((text, count, false)),
            (RestoreAnswer::Later, false) => {}
        }
    }

    /// The folder saved queues are kept in, if anything is kept on disk.
    fn queues_folder(&self) -> Option<std::path::PathBuf> {
        self.profile
            .store()
            .map(lightfxp_config::Store::queues_folder)
    }

    /// FlashFXP "Save Queue": asks under which name. An empty queue, or a
    /// profile that is not kept on disk, has nothing to save or nowhere to.
    pub fn open_save_queue(&mut self) {
        self.notice = if !self.queue.iter().any(|item| item.state.is_live()) {
            Some(self.i18n.t("queue-save-empty"))
        } else if self.queues_folder().is_none() {
            Some(self.i18n.t("queue-save-no-folder"))
        } else {
            self.save_queue = Some(SaveQueueWindow::default());
            None
        };
    }

    /// FlashFXP "Load Queue": lists the saved queues.
    pub fn open_load_queue(&mut self) {
        match self.queues_folder() {
            Some(folder) => {
                self.notice = None;
                self.load_queue = Some(LoadQueueWindow {
                    names: queue_files::saved_queues(&folder),
                    deleting: None,
                });
            }
            None => self.notice = Some(self.i18n.t("queue-save-no-folder")),
        }
    }

    /// Does what was asked for about the files of queues.
    pub fn queue_files_action(&mut self, action: QueueFilesAction) {
        let Some(folder) = self.queues_folder() else {
            return;
        };
        match action {
            QueueFilesAction::Save => {
                let Some(window) = &mut self.save_queue else {
                    return;
                };
                match queue_files::safe_name(&window.name) {
                    Some(name) => {
                        self.save_queue = None;
                        self.send(Request::SaveQueue {
                            to: queue_files::file_of(&folder, &name),
                        });
                    }
                    None => window.problem = Some("queue-save-bad-name"),
                }
            }
            QueueFilesAction::CancelSave => self.save_queue = None,
            QueueFilesAction::Load(name) => {
                match std::fs::read_to_string(queue_files::file_of(&folder, &name)) {
                    Ok(text) => {
                        self.load_queue = None;
                        self.queue_selected.clear();
                        self.send(Request::LoadQueue { text });
                    }
                    Err(error) => self.notice = Some(format!("{name}: {error}")),
                }
            }
            QueueFilesAction::Delete(name) => {
                // FlashFXP "Confirmations: Delete queue in the restore queue".
                if self.profile.settings.confirmations.delete_saved_queue {
                    if let Some(window) = &mut self.load_queue {
                        window.deleting = Some(name);
                    }
                } else {
                    self.delete_saved_queue(&folder, &name);
                }
            }
            QueueFilesAction::ConfirmDelete(go_ahead) => {
                let asked = self
                    .load_queue
                    .as_mut()
                    .and_then(|window| window.deleting.take());
                if let (Some(name), true) = (asked, go_ahead) {
                    self.delete_saved_queue(&folder, &name);
                }
            }
            QueueFilesAction::CloseLoad => self.load_queue = None,
        }
    }

    fn delete_saved_queue(&mut self, folder: &std::path::Path, name: &str) {
        if let Err(error) = std::fs::remove_file(queue_files::file_of(folder, name)) {
            self.notice = Some(format!("{name}: {error}"));
        }
        if let Some(window) = &mut self.load_queue {
            window.names = queue_files::saved_queues(folder);
        }
    }

    /// A queue was written to a file, or could not be: the one saved
    /// before leaving lets the window close, a named one is said in the log.
    fn queue_saved(&mut self, to: &std::path::Path, outcome: Result<usize, String>) {
        if self.leaving.is_some() && self.queue_file().as_deref() == Some(to) {
            self.saved_for_exit = true;
            return;
        }
        match outcome {
            Ok(count) => {
                let name = to
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                let name = name.strip_suffix(".queue.toml").unwrap_or(&name).to_owned();
                let text = self.i18n.t_with(
                    "queue-saved",
                    &[("count", count.into()), ("name", name.into())],
                );
                self.log.push(LogLine {
                    side: LogSide::App,
                    kind: LogKind::Info,
                    text,
                    time: clock(),
                });
            }
            Err(reason) => self.notice = Some(reason),
        }
    }

    /// Someone asked to close the window, and nothing is to be asked about
    /// it any more. Returns whether it may close now. With FlashFXP's "Auto
    /// save queue on exit" the queue is written first, and the window
    /// closes when that is done; with neither that nor "Auto save queue on
    /// change" the queue of this run is not kept at all.
    pub fn leave(&mut self) -> bool {
        if !self.request_exit() {
            return false;
        }
        if self.saved_for_exit {
            return true;
        }
        if let Some(since) = self.leaving {
            // A save that never answers does not hold the window for ever.
            return since.elapsed() > std::time::Duration::from_secs(3);
        }
        let general = &self.profile.settings.general;
        let (on_exit, on_change) = (
            general.autosave_queue_on_exit,
            general.autosave_queue_on_change,
        );
        match self.queue_file() {
            Some(file) if on_exit && self.live.is_some() => {
                self.leaving = Some(std::time::Instant::now());
                self.send(Request::SaveQueue { to: file });
                false
            }
            Some(file) if !on_exit && !on_change => {
                let _ = std::fs::remove_file(file);
                true
            }
            _ => true,
        }
    }

    fn queue_file_windows(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        if let Some(window) = &mut self.save_queue {
            actions.extend(queue_files::save_window(ctx, window, &self.i18n));
        }
        if let Some(window) = &self.load_queue {
            actions.extend(queue_files::load_window(ctx, window, &self.i18n));
        }
        for action in actions {
            self.queue_files_action(action);
        }
        if let Some((_, count, confirming)) = &self.queue_restore
            && let Some(answer) = queue_files::restore_window(ctx, *count, *confirming, &self.i18n)
        {
            self.answer_queue_restore(answer);
        }
    }

    fn pane_mut(&mut self, pane: PaneId) -> &mut Pane {
        match pane {
            PaneId::Left => &mut self.left,
            PaneId::Right => &mut self.right,
        }
    }

    fn set_connecting(&mut self, pane: PaneId, connecting: bool) {
        if let Some(slot) = self.connecting.get_mut(usize::from(pane == PaneId::Right)) {
            *slot = connecting;
        }
    }

    /// What the program is doing, as its icon says it: transferring,
    /// connecting, connected, or nothing of the kind.
    #[must_use]
    pub fn activity(&self) -> crate::icon::Activity {
        let on_a_site =
            |view: &Pane| matches!(view.security, Security::Plain | Security::Encrypted(_));
        crate::icon::Activity::of(
            self.queue_running,
            self.connecting.contains(&true),
            on_a_site(&self.left) || on_a_site(&self.right),
        )
    }

    /// Connects a pane, and keeps what the addresses of its files will
    /// start with, for "Copy URL".
    fn connect_pane(&mut self, pane: PaneId, spec: Box<ConnectionSpec>) {
        if let Some(slot) = self.url_bases.get_mut(usize::from(pane == PaneId::Right)) {
            *slot = Some(UrlBase::of(&spec));
        }
        self.set_connecting(pane, true);
        self.send(Request::Connect { pane, spec });
    }

    /// FlashFXP "Copy URL": the addresses of what is selected in a pane
    /// that shows a site, one to a line. Never with a user name or a
    /// password in them.
    #[must_use]
    pub fn selection_urls(&self, pane: PaneId) -> Vec<String> {
        let view = match pane {
            PaneId::Left => &self.left,
            PaneId::Right => &self.right,
        };
        let connected = matches!(view.security, Security::Plain | Security::Encrypted(_));
        let base = self
            .url_bases
            .get(usize::from(pane == PaneId::Right))
            .and_then(Option::as_ref)
            .filter(|_| connected);
        let Some(base) = base else {
            return Vec::new();
        };
        view.selected
            .iter()
            .filter_map(|index| view.rows.get(*index))
            .map(|row| base.url_of(&view.path, &row.name))
            .collect()
    }

    fn send(&self, request: Request) {
        if let Some(live) = &self.live {
            live.send(request);
        }
    }

    /// Folds the engine's news into the view models.
    fn take_events(&mut self) {
        while let Some(event) = self.live.as_mut().and_then(Live::next_event) {
            self.handle_event(event);
        }
    }

    #[expect(clippy::too_many_lines, reason = "one match arm per kind of event")]
    fn handle_event(&mut self, event: Event) {
        // FlashFXP "Sounds": told before the event changes what is shown,
        // so that a pane that closes is still known to have been on a site.
        if let Some(sound) = self.sound_of(&event) {
            self.bell.ring(sound, &self.profile.settings.sounds);
        }
        // A connection being made is over when the pane opens, closes, is
        // refused or fails.
        match &event {
            Event::PaneOpened { pane, .. }
            | Event::PaneClosed { pane }
            | Event::CertificateRefused { pane, .. }
            | Event::HostKeyRefused { pane, .. }
            | Event::EncryptionRefused { pane, .. }
            | Event::Failed {
                pane: Some(pane), ..
            } => self.set_connecting(*pane, false),
            _ => {}
        }
        // Nor is the file of an address copied waited for where the
        // connection or the folder could not be had.
        if let Event::PaneClosed { pane }
        | Event::Failed {
            pane: Some(pane), ..
        } = &event
        {
            let _ = self.copied_file.take_if(|wanted| wanted.pane == *pane);
        }
        match event {
            Event::PaneOpened {
                pane,
                title,
                security,
            } => {
                let view = self.pane_mut(pane);
                view.tree = crate::tree::FolderTree::default();
                view.title = title;
                view.security = match security {
                    PaneSecurity::Local => Security::Local,
                    PaneSecurity::Clear => Security::Plain,
                    PaneSecurity::Encrypted(protocol) => Security::Encrypted(protocol),
                };
                if view.security != Security::Local {
                    let site = view.title.clone();
                    let behaviour = &self.profile.settings.behaviour;
                    // FlashFXP "Activate FlashFXP window on connect".
                    self.focus_pending |= behaviour.activate_on_connect;
                    // FlashFXP "Clear graph on connect".
                    if self.profile.settings.graph.clear_on_connect {
                        self.speed_graph.clear();
                    }
                    // FlashFXP "Pop up window for login messages".
                    if behaviour.popup_login_messages {
                        let side = match pane {
                            PaneId::Left => LogSide::Left,
                            PaneId::Right => LogSide::Right,
                        };
                        if let Some(said) = model::login_banner(&self.log, side) {
                            self.login_message = Some((site, said));
                        }
                    }
                }
            }
            Event::PaneClosed { pane } => {
                // What was found there can no longer be fetched or gone to.
                if self
                    .search
                    .as_ref()
                    .is_some_and(|window| window.pane == pane)
                {
                    self.search = None;
                }
                if self
                    .space
                    .as_ref()
                    .is_some_and(|window| window.pane == pane)
                {
                    self.space = None;
                }
                let view = self.pane_mut(pane);
                view.title.clear();
                view.security = Security::Offline;
                view.path.clear();
                view.rows.clear();
                view.selected.clear();
                view.tree = crate::tree::FolderTree::default();
            }
            Event::Listing {
                pane,
                path,
                entries,
            } => {
                let mut rows = live::rows(&entries);
                let local = self.pane_mut(pane).security == Security::Local;
                if !self.shows_hidden(local) {
                    rows.retain(|row| !row.name.starts_with('.'));
                }
                let sorting = self.sorting_of(pane);
                model::sort_rows(&mut rows, sorting);
                // FlashFXP "Folder Tree: Auto expand folders".
                let expand = self.profile.settings.file_browser.tree_auto_expand;
                let view = self.pane_mut(pane);
                view.path = String::from_utf8_lossy(&path).into_owned();
                view.rows = rows;
                view.selected.clear();
                view.learn_folders(expand);
                self.copied_file_listed(pane);
                let view = self.pane_mut(pane);
                // Where the next run starts, if it is to start where this one was.
                let shown = view.path.clone();
                if local && self.profile.remembered.local_folder != shown {
                    self.profile.remembered.local_folder = shown;
                    self.profile.save_remembered();
                }
            }
            Event::Log { pane, kind, text } => {
                let side = match pane {
                    Some(PaneId::Left) => LogSide::Left,
                    Some(PaneId::Right) => LogSide::Right,
                    None => LogSide::App,
                };
                let kind = match kind {
                    EngineLogKind::Command => LogKind::Command,
                    EngineLogKind::Reply => LogKind::Reply,
                    EngineLogKind::Note => LogKind::Info,
                    EngineLogKind::Error => LogKind::Error,
                };
                if let Some((_, files)) = &mut self.session_log {
                    let tag = match side {
                        LogSide::Left => "[L]",
                        LogSide::Right => "[R]",
                        LogSide::App => "   ",
                    };
                    files.line(self.logged_activity, tag, &text);
                }
                self.log.push(LogLine {
                    side,
                    kind,
                    text,
                    time: clock(),
                });
                // FlashFXP "Session status window line limit".
                let limit =
                    (self.profile.settings.general.status_line_limit as usize).max(LOG_FLOOR);
                if self.log.len() > limit {
                    self.log.drain(..self.log.len() - limit);
                }
            }
            Event::CertificateRefused {
                pane,
                spec,
                host,
                fingerprint,
                reason,
            } => {
                self.certificate = Some(CertificatePrompt {
                    pane,
                    spec,
                    host,
                    fingerprint,
                    reason,
                });
            }
            Event::QueueSaved { to, outcome } => self.queue_saved(&to, outcome),
            Event::Fetched { to, outcome, .. } => self.fetched(&to, outcome),
            Event::PutBack { from, outcome, .. } => {
                if let Some(edit) = self.edits.iter_mut().find(|edit| edit.local == from) {
                    edit.state = match outcome {
                        Ok(()) => EditState::Uploaded,
                        Err(reason) => EditState::Failed(reason),
                    };
                }
            }
            Event::Scheduled(schedule) => self.scheduled = schedule,
            // Said in the log by the engine, and with a sound if there is one.
            Event::ScheduleStarted
            | Event::ScheduleStopped
            | Event::ConnectionLost { .. }
            | Event::KeptAlive { .. } => {}
            // The engine looks through one site at a time for one asker:
            // whichever window is waiting takes what comes.
            Event::SearchLooking { pane, folder } => {
                let folder = String::from_utf8_lossy(&folder).into_owned();
                if let Some(window) = self.space.as_mut().filter(|w| w.pane == pane && w.running) {
                    window.looking_in = folder;
                } else if let Some(window) =
                    self.search.as_mut().filter(|w| w.pane == pane && w.running)
                {
                    window.looking_in = folder;
                }
            }
            Event::SearchFound { pane, hits } => {
                if let Some(window) = self.space.as_mut().filter(|w| w.pane == pane && w.running) {
                    window.count(&hits);
                } else if let Some(window) =
                    self.search.as_mut().filter(|w| w.pane == pane && w.running)
                {
                    window.hits.extend(hits);
                }
            }
            Event::SearchEnded {
                pane,
                folders,
                found,
                unreadable,
                stopped,
            } => {
                let ended = Ended {
                    folders,
                    found,
                    unreadable,
                    stopped,
                };
                if let Some(window) = self.space.as_mut().filter(|w| w.pane == pane && w.running) {
                    window.running = false;
                    window.ended = Some(ended);
                } else if let Some(window) =
                    self.search.as_mut().filter(|w| w.pane == pane && w.running)
                {
                    window.running = false;
                    window.ended = Some(ended);
                }
            }
            Event::EncryptionRefused {
                pane,
                spec,
                host,
                reason,
            } => {
                self.encryption = Some(EncryptionPrompt {
                    pane,
                    spec,
                    host,
                    reason,
                });
            }
            Event::HostKeyRefused {
                pane,
                spec,
                host,
                algorithm,
                fingerprint,
                changed,
            } => {
                self.host_key = Some(HostKeyPrompt {
                    pane,
                    spec,
                    host,
                    algorithm,
                    fingerprint,
                    changed,
                });
            }
            Event::QueueAdded { at, items } => {
                // The engine counts only what is still to do; rows of finished
                // items are kept here for show and do not count.
                let index = self
                    .queue
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.state.is_live())
                    .nth(at)
                    .map_or(self.queue.len(), |(index, _)| index);
                let rows = items.into_iter().map(|item| QueueItem {
                    id: item.id,
                    name: item.name,
                    kind: match item.kind {
                        TransferKind::Download => QueueKind::Download,
                        TransferKind::Upload => QueueKind::Upload,
                        TransferKind::SiteToSite => QueueKind::SiteToSite,
                        TransferKind::LocalCopy => QueueKind::Copy,
                        TransferKind::Action => QueueKind::Action,
                    },
                    folder: item.folder,
                    source: item.source,
                    target: item.target,
                    size: item.size,
                    state: queue_state(item.state),
                });
                self.queue.splice(index..index, rows);
            }
            Event::QueueRemoved { ids } => {
                self.queue.retain(|item| !ids.contains(&item.id));
                self.queue_selected.retain(|id| !ids.contains(id));
            }
            Event::QueueOrder { ids } => {
                // Finished rows first, as they were; then the rest as the engine has them.
                let position = |item: &QueueItem| ids.iter().position(|id| *id == item.id);
                self.queue
                    .sort_by_key(|item| position(item).map_or(0, |index| index + 1));
            }
            Event::ItemSize { id, size } => {
                // A folder of this computer, weighed while it waits.
                if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
                    item.size = Some(size);
                }
            }
            Event::ItemState { id, state } => {
                self.log_item_state(id, &state);
                let opened_folder = state == ItemState::Done
                    && self.queue.iter().any(|item| item.id == id && item.folder);
                if opened_folder {
                    // A folder is replaced by what was inside it.
                    self.queue.retain(|item| item.id != id);
                } else {
                    self.set_queue_state(id, queue_state(state));
                }
            }
            Event::Progress {
                id,
                bytes,
                resumed_from,
                bytes_per_second,
            } => {
                if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
                    // Display only: a rounding error in a progress bar is harmless.
                    #[expect(clippy::cast_precision_loss, reason = "display only")]
                    let fraction = |part: u64| {
                        item.size
                            .filter(|size| *size > 0)
                            .map_or(0.0, |size| (part as f32 / size as f32).min(1.0))
                    };
                    let (progress, existing) = (fraction(bytes), fraction(resumed_from));
                    item.state = QueueState::Active {
                        progress,
                        existing,
                        bytes_per_second,
                    };
                }
            }
            Event::QueueRunning(running) => {
                if running && !self.queue_running {
                    // A new run: what earlier runs finished is no longer news.
                    self.queue.retain(|item| item.state.is_live());
                }
                self.queue_running = running;
                self.queue_started = running.then(std::time::Instant::now);
            }
            Event::QueueFinished {
                action,
                done,
                failed,
                skipped,
            } => {
                self.logged_activity = Activity::Session;
                if let Some((_, files)) = &mut self.session_log {
                    files.summary(done, failed, skipped);
                }
                self.flash_pending = self.profile.settings.transfer.flash_on_complete;
                self.ask = None;
                self.queue_ended(action);
            }
            Event::Ask {
                name,
                source,
                target,
                timeout_seconds,
                ..
            } => {
                self.ask = Some(AskPrompt {
                    name,
                    source: source.size,
                    target: target.size,
                    timeout_seconds,
                });
            }
            Event::Failed { message, .. } => self.notice = Some(message),
        }
    }

    fn set_queue_state(&mut self, id: u64, state: QueueState) {
        if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
            item.state = state;
        }
    }

    /// Connects the active pane to the address in the quick-connect box.
    pub fn connect(&mut self) {
        match Site::parse(self.quick_connect.trim()) {
            Ok(mut site) => {
                if site.password.is_none() && !self.password.is_empty() {
                    site.password = Some(self.password.clone());
                }
                self.notice = None;
                // A password typed into the address must not stay on screen.
                self.quick_connect = site.without_password();
                self.connect_address(self.active, &site);
            }
            Err(error) => {
                self.notice = Some(self.i18n.t_with(
                    "status-address-invalid",
                    &[("reason", error.to_string().into())],
                ));
            }
        }
    }

    /// Connects a pane to an address: one typed, or one copied.
    fn connect_address(&mut self, pane: PaneId, site: &Site) {
        // FlashFXP "Include Quick Connect sites in history".
        if self.profile.settings.behaviour.quick_connect_in_history {
            self.remember_quick_connect(site);
        }
        // An address goes through the default proxy, like a site that
        // leaves the choice to the preferences.
        let settings = &self.profile.settings;
        let choice = ProxyChoice::Global;
        let proxy_password = self.proxy_password(&choice);
        let spec = ConnectionSpec::from_address(site, settings, &self.trusted).through(
            settings,
            &choice,
            proxy_password.as_deref(),
        );
        match spec {
            Ok(spec) => self.connect_pane(pane, Box::new(spec)),
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    /// FlashFXP "Updates": from here on the program can ask whether a
    /// newer version exists: `fetch` gets the list of releases at `feed`,
    /// `open` shows a page to the user. Not called, no check is ever made.
    pub fn use_updates(
        &mut self,
        fetch: crate::updates::Fetch,
        feed: &str,
        show: crate::updates::ShowPage,
    ) {
        self.update_means = Some(crate::updates::Means {
            fetch,
            feed: feed.to_owned(),
            show,
        });
    }

    /// Whether a check for updates can be made in this run.
    #[must_use]
    pub const fn can_check_for_updates(&self) -> bool {
        self.update_means.is_some()
    }

    /// Asks, aside, whether a newer version exists. `asked` says a person
    /// wants to know now: the answer is then shown whatever it is, while a
    /// check the program makes by itself speaks up only for a new version.
    pub fn check_for_updates(&mut self, asked: bool) {
        let Some(crate::updates::Means { fetch, feed, .. }) = self.update_means.clone() else {
            return;
        };
        if asked {
            self.update_notice = Some(UpdateNotice::Checking);
        }
        if let Some((_, by_hand)) = &mut self.update_check {
            // One on its way already: its answer will do for both.
            *by_hand |= asked;
            return;
        }
        let settings = &self.profile.settings.updates;
        let password = self.profile.secret("updates/web-proxy");
        let route = crate::updates::route(settings, password.as_deref());
        let channel = settings.channel;
        let (verdict, arrives) = std::sync::mpsc::channel();
        let checking = std::thread::Builder::new()
            .name("updates".to_owned())
            .spawn(move || {
                // Nobody waiting any more is no trouble.
                let _ = verdict.send(crate::updates::check(fetch, &feed, &route, channel));
            });
        if checking.is_ok() {
            self.update_check = Some((arrives, asked));
            // Checked, as far as "every N days" goes, whatever comes of it.
            self.profile.remembered.last_update_check = Some(crate::updates::now());
            self.profile.save_remembered();
        } else if asked {
            self.update_notice = Some(UpdateNotice::Failed(
                "the check could not be started".to_owned(),
            ));
        }
    }

    /// FlashFXP "Auto check for update every N days", and the verdict of
    /// a check that has come back.
    fn follow_updates(&mut self, ctx: &egui::Context) {
        let settings = &self.profile.settings.updates;
        let due = self.update_means.is_some()
            && self.update_check.is_none()
            && settings.check_automatically
            && crate::updates::due(
                self.profile.remembered.last_update_check,
                crate::updates::now(),
                settings.check_every_days,
            );
        if due {
            self.check_for_updates(false);
        }
        let Some((arrives, asked)) = &self.update_check else {
            return;
        };
        let asked = *asked;
        let verdict = match arrives.try_recv() {
            Ok(verdict) => verdict,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                // Nothing else would look again when it comes.
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                crate::updates::Verdict::Failed("the check ended without an answer".to_owned())
            }
        };
        self.update_check = None;
        let notice = match verdict {
            crate::updates::Verdict::Newer(version) => {
                Some(UpdateNotice::Newer(version.to_string()))
            }
            crate::updates::Verdict::Latest => asked.then_some(UpdateNotice::Latest),
            crate::updates::Verdict::Failed(reason) => {
                asked.then_some(UpdateNotice::Failed(reason))
            }
        };
        if notice.is_some() || asked {
            self.update_notice = notice;
        }
    }

    /// The window that says what a check for updates found.
    fn update_window(&mut self, ctx: &egui::Context) {
        let Some(notice) = self.update_notice.clone() else {
            return;
        };
        let running = crate::updates::running().to_string();
        let said = match &notice {
            UpdateNotice::Checking => self.i18n.t("updates-checking"),
            UpdateNotice::Newer(version) => self.i18n.t_with(
                "updates-available",
                &[
                    ("version", version.clone().into()),
                    ("running", running.into()),
                ],
            ),
            UpdateNotice::Latest => self
                .i18n
                .t_with("updates-latest", &[("running", running.into())]),
            UpdateNotice::Failed(reason) => self
                .i18n
                .t_with("updates-failed", &[("reason", reason.clone().into())]),
        };
        let (mut open, mut close, mut show_page) = (true, false, false);
        egui::Window::new(self.i18n.t("updates-title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.label(said);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if matches!(notice, UpdateNotice::Newer(_)) {
                        show_page = ui.button(self.i18n.t("updates-open")).clicked();
                    }
                    close = ui.button(self.i18n.t("action-close")).clicked();
                });
            });
        if show_page {
            // The page of the project's releases, never an address that
            // came with the answer.
            if let Some(means) = &self.update_means
                && let Err(error) = (means.show)(crate::updates::DOWNLOADS)
            {
                self.notice = Some(error);
            }
            close = true;
        }
        if close || !open {
            self.update_notice = None;
        }
    }

    /// FlashFXP "Minimize to system tray": from here on there is a tray
    /// to minimise to. Not called, the window is never put away: without
    /// an icon nothing could bring it back.
    pub fn use_tray(&mut self, driver: Box<dyn crate::tray::Driver>) {
        self.tray = Some(driver);
    }

    /// Whether the window is put away in the tray.
    #[must_use]
    pub const fn in_tray(&self) -> bool {
        self.minimizer.hidden()
    }

    /// FlashFXP "Extended taskbar tray tooltip window": what the icon in
    /// the tray says under the pointer. The program's name; with the
    /// option, also what is being transferred and how much waits.
    #[must_use]
    pub fn tray_tooltip(&self) -> String {
        let name = self.i18n.t("app-title");
        if !self.profile.settings.behaviour.extended_tray_tooltip {
            return name;
        }
        let moving = self.queue.iter().find_map(|item| match item.state {
            QueueState::Active {
                bytes_per_second, ..
            } => Some(self.i18n.t_with(
                "status-transferring",
                &[
                    ("name", item.name.clone().into()),
                    ("speed", self.display().speed(bytes_per_second).into()),
                ],
            )),
            _ => None,
        });
        let waiting = self
            .i18n
            .t_with("queue-items", &[("count", self.queue.len().into())]);
        format!(
            "{name}\n{}\n{waiting}",
            moving.unwrap_or_else(|| self.i18n.t("status-idle"))
        )
    }

    /// Puts the window away in the tray or brings it back, and keeps the
    /// icon as it should be.
    fn follow_tray(&mut self, ctx: &egui::Context) {
        let Some(driver) = self.tray.as_mut() else {
            return;
        };
        let asked = driver.asked();
        // Only with a tray to be seen in; one that goes away while the
        // window is in it sends the window back.
        let wanted = self.profile.settings.behaviour.minimize_to_tray && driver.available();
        let minimized = driver
            .puts_windows_away()
            .then(|| ctx.input(|input| input.viewport().minimized))
            .flatten();
        match self.minimizer.step(wanted, minimized, asked) {
            crate::tray::Move::Stay => {}
            crate::tray::Move::Hide => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            crate::tray::Move::Restore => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        if wanted && asked == Some(crate::tray::Asked::Quit) {
            // Through the door everyone leaves by: it may have to ask.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let look = self
            .minimizer
            .icon_shown(wanted, minimized)
            .then(|| crate::tray::Look {
                tooltip: self.tray_tooltip(),
                show: self.i18n.t("tray-show"),
                quit: self.i18n.t("menu-session-exit"),
            });
        if look != self.tray_shown {
            if let Some(driver) = self.tray.as_mut() {
                driver.show(look.as_ref());
            }
            self.tray_shown = look;
        }
    }

    /// FlashFXP "Sounds": from here on the files of the sound events that
    /// happen are handed to whoever holds what this returns, to be played.
    /// Not called, nothing makes a sound.
    pub fn sound_events(&mut self) -> std::sync::mpsc::Receiver<std::path::PathBuf> {
        self.bell.listen()
    }

    /// The sound an event of the engine is to make, if it is one of those
    /// FlashFXP has a sound for.
    #[must_use]
    pub fn sound_of(&self, event: &Event) -> Option<crate::sounds::Sound> {
        use crate::sounds::Sound;
        let on_a_site = |pane: PaneId| {
            let view = match pane {
                PaneId::Left => &self.left,
                PaneId::Right => &self.right,
            };
            matches!(view.security, Security::Plain | Security::Encrypted(_))
        };
        match event {
            Event::PaneOpened { security, .. } => {
                (*security != PaneSecurity::Local).then_some(Sound::Connect)
            }
            // A pane that was on a site, not one that never got there.
            Event::PaneClosed { pane } => on_a_site(*pane).then_some(Sound::Disconnect),
            Event::ConnectionLost { .. } => Some(Sound::ConnectionLost),
            Event::KeptAlive { .. } => Some(Sound::KeepAliveSent),
            Event::QueueFinished { .. } => Some(Sound::QueueComplete),
            Event::Failed { .. } => Some(Sound::Error),
            Event::Ask { .. } => Some(Sound::FileExists),
            Event::ItemState {
                state: ItemState::Failed(_),
                ..
            } => Some(Sound::TransferError),
            Event::ScheduleStarted => Some(Sound::ScheduleStart),
            Event::ScheduleStopped => Some(Sound::ScheduleEnd),
            // A search that ran to its end, for whichever window asked.
            Event::SearchEnded {
                pane,
                stopped: false,
                ..
            } => {
                let space = self
                    .space
                    .as_ref()
                    .is_some_and(|window| window.pane == *pane && window.running);
                Some(if space {
                    Sound::SpaceCalculated
                } else {
                    Sound::SearchCompleted
                })
            }
            Event::PutBack {
                outcome: Ok(()), ..
            } => Some(Sound::EditUploaded),
            _ => None,
        }
    }

    /// FlashFXP `app.browser.delete.recycle`: from here on what is deleted
    /// on this computer goes to the system's bin, while the preferences
    /// say so. Not called, deletions are for good: a test must never fill
    /// the bin of whoever runs it.
    pub fn use_system_bin(&mut self) {
        self.use_bin(crate::bin::system);
    }

    /// The same with something else for a bin: what a test deletes goes
    /// where the test says.
    pub fn use_bin(&mut self, bin: lightfxp_engine::service::Bin) {
        self.has_bin = true;
        self.send(Request::UseBin(Some(bin)));
    }

    /// FlashFXP "URL Clipboard Monitor": starts taking up the addresses
    /// copied on this computer. Returns the end to tell what the
    /// clipboard holds; nothing reads the clipboard until something does
    /// that, which only the real program does.
    pub fn watch_clipboard(&mut self) -> crate::clipboard::Feed {
        let (feed, watch) = crate::clipboard::monitor();
        watch.set_wanted(self.clipboard_on);
        self.clipboard = Some(watch);
        feed
    }

    /// Turns the monitor on or off, and remembers which for "Use previous
    /// setting".
    pub fn set_clipboard_monitor(&mut self, on: bool) {
        self.clipboard_on = on;
        if self.profile.remembered.clipboard_monitor != Some(on) {
            self.profile.remembered.clipboard_monitor = Some(on);
            self.profile.save_remembered();
        }
    }

    /// Takes up an address that was copied since the last frame.
    fn follow_clipboard(&mut self) {
        // A change of the preference is followed; saving the others
        // leaves what the menu chose.
        let setting = self.profile.settings.actions.clipboard_monitor;
        if setting != self.clipboard_setting {
            self.clipboard_setting = setting;
            self.clipboard_on = clipboard_at_start(&self.profile);
        }
        let Some(watch) = &self.clipboard else {
            return;
        };
        watch.set_wanted(self.clipboard_on);
        let copied = watch.take();
        if let Some(address) = copied.filter(|_| self.clipboard_on) {
            self.address_copied(&address);
        }
    }

    /// What is done with the address of a site that was copied: the pane
    /// that is on that site, or one that shows no site, goes to the folder
    /// the address is in, and the file it names is queued towards the
    /// other pane (transferred, with "Auto Transfer"). A pane on another
    /// site is not taken from it without asking.
    pub fn address_copied(&mut self, address: &str) {
        let Ok(site) = Site::parse(address) else {
            return;
        };
        let on_a_site =
            |view: &Pane| matches!(view.security, Security::Plain | Security::Encrypted(_));
        let there = PaneId::BOTH.into_iter().find(|pane| {
            let (view, base) = match pane {
                PaneId::Left => (&self.left, self.url_bases.first()),
                PaneId::Right => (&self.right, self.url_bases.get(1)),
            };
            on_a_site(view)
                && base
                    .and_then(Option::as_ref)
                    .is_some_and(|base| base.is_at(&site.host, site.port))
        });
        if let Some(pane) = there {
            return self.take_copied(pane, &site, false);
        }
        let (left, right) = (on_a_site(&self.left), on_a_site(&self.right));
        match (left, right) {
            // Room for it: the right pane first, as a site usually is.
            (_, false) => self.take_copied(PaneId::Right, &site, true),
            (false, true) if self.left.security == Security::Offline => {
                self.take_copied(PaneId::Left, &site, true);
            }
            // A site would have to be left: the one opposite this
            // computer's files, or the right one of two.
            _ => self.clipboard_question = Some((PaneId::Right, address.to_owned())),
        }
    }

    /// Goes where an address copied points, in that pane, connecting it
    /// first if it is not there yet.
    fn take_copied(&mut self, pane: PaneId, site: &Site, connect: bool) {
        let (folder, name) = crate::clipboard::folder_and_file(&site.path);
        self.copied_file = name.map(|name| CopiedFile {
            pane,
            folder: folder.clone(),
            name,
            sought: connect,
        });
        self.notice = Some(self.i18n.t_with(
            "clipboard-taken",
            &[("address", site.without_password().into())],
        ));
        if connect {
            // The connection starts in the folder, not at the file.
            let mut site = site.clone();
            site.path.clone_from(&folder);
            self.connect_address(pane, &site);
        } else if !folder.is_empty() {
            self.send(Request::ChangeDirectory { pane, path: folder });
        } else {
            self.send(Request::Refresh { pane });
        }
    }

    /// A pane was listed: if the file of an address copied was waited for
    /// there, it is queued or transferred now.
    fn copied_file_listed(&mut self, pane: PaneId) {
        let Some(wanted) = self.copied_file.take_if(|wanted| wanted.pane == pane) else {
            return;
        };
        let view = self.pane_mut(pane);
        let same_folder = |one: &[u8], other: &[u8]| {
            let trimmed = |path: &[u8]| {
                let mut path = path.to_vec();
                while path.len() > 1 && path.ends_with(b"/") {
                    path.pop();
                }
                path
            };
            trimmed(one) == trimmed(other)
        };
        let here = wanted.folder.is_empty() || same_folder(view.path.as_bytes(), &wanted.folder);
        let found = view
            .rows
            .iter()
            .position(|row| row.raw_name == wanted.name)
            .filter(|_| here);
        let shown = String::from_utf8_lossy(&wanted.name).into_owned();
        match found {
            Some(index) => {
                view.selected = BTreeSet::from([index]);
                self.active = pane;
                // FlashFXP "Clipboard > Auto Transfer".
                if self.profile.settings.actions.clipboard_auto_transfer {
                    self.transfer_selection();
                } else {
                    self.queue_selection();
                }
                self.notice = Some(
                    self.i18n
                        .t_with("clipboard-queued", &[("name", shown.into())]),
                );
            }
            // The connection began somewhere else: the folder once more.
            None if !here && wanted.sought => {
                let folder = wanted.folder.clone();
                self.copied_file = Some(CopiedFile {
                    sought: false,
                    ..wanted
                });
                self.send(Request::ChangeDirectory { pane, path: folder });
            }
            None => {
                self.notice = Some(
                    self.i18n
                        .t_with("clipboard-not-found", &[("name", shown.into())]),
                );
            }
        }
    }

    /// Asks before a pane leaves its site for an address copied.
    fn clipboard_window(&mut self, ctx: &egui::Context) {
        let Some((pane, address)) = &self.clipboard_question else {
            return;
        };
        let (pane, address) = (*pane, address.clone());
        let Ok(site) = Site::parse(&address) else {
            self.clipboard_question = None;
            return;
        };
        let mut answer = None;
        egui::Window::new(self.i18n.t("clipboard-title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(self.i18n.t("clipboard-ask"));
                ui.add(egui::Label::new(RichText::new(site.without_password()).monospace()).wrap());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("clipboard-connect")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(self.i18n.t("clipboard-ignore")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(connect) = answer {
            self.clipboard_question = None;
            if connect {
                self.take_copied(pane, &site, true);
            }
        }
    }

    /// FlashFXP "Quick Connect sites to keep in history": the address joins
    /// the history, and its password the vault when that is open.
    fn remember_quick_connect(&mut self, site: &Site) {
        let limit = self.profile.settings.general.quick_connect_history as usize;
        if limit == 0 {
            return;
        }
        let (entry, password) = SiteEntry::from_address(site);
        let (id, dropped) = self.profile.book.remember_quick_connect(entry, limit);
        let outcome = (|| {
            for old in &dropped {
                self.profile.forget_secrets(old)?;
            }
            if let (Some(password), Some(entry)) = (
                password,
                self.profile
                    .book
                    .quick_connect
                    .iter()
                    .find(|entry| entry.id == id)
                    .cloned(),
            ) {
                self.profile.set_password(&entry, &password)?;
            }
            self.profile.save_sites()
        })();
        if let Err(error) = outcome {
            self.notice = Some(error.to_string());
        }
    }

    /// Connects a pane to a site of the Site Manager. When the password is
    /// not at hand it is asked for first: the master password if the vault
    /// is locked, the site's own otherwise.
    pub fn connect_site(&mut self, pane: PaneId, id: &str) {
        let Some(entry) = self.profile.book.site(id).cloned() else {
            return;
        };
        self.notice = None;
        if self.profile.remembered.last_site != id {
            id.clone_into(&mut self.profile.remembered.last_site);
            self.profile.save_remembered();
        }
        // Over SSH a key, or the agent, is enough: a stored password is
        // used to fall back on, and none is asked for.
        let key_based = entry.connection == ConnectionType::Sftp
            && matches!(entry.login, LoginType::Key | LoginType::Agent);
        let needs_password = entry.login != LoginType::Anonymous && !key_based;
        let password = self.session_passwords.get(id).cloned().or_else(|| {
            self.profile
                .password_of(&entry)
                .filter(|_| entry.stores_password())
        });

        if needs_password && password.is_none() {
            let locked = matches!(self.profile.vault, VaultState::Locked);
            if locked && entry.stores_password() {
                self.ask_master_password(Some((pane, id.to_owned())));
            } else {
                self.ask_password(pane, &entry);
            }
            return;
        }
        if needs_password && entry.user.is_empty() {
            return self.ask_password(pane, &entry);
        }
        let credentials = Credentials {
            user: None,
            password,
            ..Credentials::default()
        };
        self.connect_with(pane, &entry, credentials);
    }

    fn ask_password(&mut self, pane: PaneId, entry: &SiteEntry) {
        self.password_prompt = Some(PasswordPrompt {
            pane,
            site: entry.id.clone(),
            name: entry.name.clone(),
            user: entry.user.clone(),
            ask_user: entry.user.is_empty(),
            password: String::new(),
        });
    }

    /// The stored password of the proxy a choice comes down to, if any.
    fn proxy_password(&self, choice: &ProxyChoice) -> Option<String> {
        let name = ConnectionSpec::proxy_profile(&self.profile.settings, choice)?;
        self.profile.secret(&format!("proxy/{name}"))
    }

    fn connect_with(&mut self, pane: PaneId, entry: &SiteEntry, mut credentials: Credentials) {
        if credentials.proxy_password.is_none() {
            credentials.proxy_password = self.proxy_password(&entry.proxy);
        }
        // One typed earlier in this run, for a proxy that asks.
        if credentials.proxy_password.is_none()
            && let Some(name) = ConnectionSpec::proxy_profile(&self.profile.settings, &entry.proxy)
        {
            credentials.proxy_password = self.session_proxy_passwords.get(name).cloned();
        }
        let asked_with = credentials.clone();
        if entry.login == LoginType::Key && credentials.private_key.is_none() {
            credentials.private_key = self.private_key_of(entry);
        }
        let options = self
            .profile
            .book
            .options_for(&self.profile.settings.site, entry);
        // FlashFXP "Activate synchronized browsing on connect".
        if options.synchronized_browsing {
            self.synchronized_browsing = true;
        }
        let built = ConnectionSpec::from_site(
            entry,
            options,
            &self.profile.settings,
            credentials,
            &self.trusted,
        );
        match built {
            Ok(spec) => {
                // FlashFXP shows the site's local folder beside it. Not in
                // the place of another site: two sites side by side are
                // what a site-to-site transfer is made from.
                let beside = &self.pane_mut(pane.other()).security;
                let beside_is_a_site = matches!(beside, Security::Plain | Security::Encrypted(_));
                if !entry.local_path.is_empty() && !beside_is_a_site {
                    self.send(Request::OpenLocal {
                        pane: pane.other(),
                        path: entry.local_path.clone().into(),
                    });
                }
                self.connect_pane(pane, Box::new(spec));
            }
            Err(SpecError::NoPassword | SpecError::NoUser) => self.ask_password(pane, entry),
            Err(SpecError::NoProxyPassword(proxy)) => {
                self.proxy_prompt = Some(ProxyPrompt {
                    pane,
                    site: entry.id.clone(),
                    credentials: asked_with,
                    proxy,
                    password: String::new(),
                });
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    /// The private key a site logs in with: from the vault, where the key
    /// manager keeps them by name, or from the file the site names.
    fn private_key_of(&self, entry: &SiteEntry) -> Option<String> {
        entry
            .private_key_secret()
            .and_then(|name| self.profile.secret(&name))
            .or_else(|| std::fs::read_to_string(entry.private_key.trim()).ok())
    }

    /// Whether the password of a proxy is being asked for.
    #[must_use]
    pub fn asks_for_proxy_password(&self) -> bool {
        self.proxy_prompt.is_some()
    }

    /// Answers the question about a proxy's password: `None` gives up. The
    /// password is remembered until the application closes, as a site's is.
    pub fn answer_proxy_password(&mut self, answer: Option<&str>) {
        let Some(prompt) = self.proxy_prompt.take() else {
            return;
        };
        let (Some(password), Some(entry)) = (answer, self.profile.book.site(&prompt.site).cloned())
        else {
            return;
        };
        self.session_proxy_passwords
            .insert(prompt.proxy, password.to_owned());
        let credentials = Credentials {
            proxy_password: Some(password.to_owned()),
            ..prompt.credentials
        };
        self.connect_with(prompt.pane, &entry, credentials);
    }

    fn proxy_password_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &mut self.proxy_prompt else {
            return;
        };
        let i18n = &self.i18n;
        let mut decision = None;
        egui::Window::new(i18n.t("proxy-password-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(i18n.t_with(
                    "proxy-password-question",
                    &[("proxy", prompt.proxy.clone().into())],
                ));
                ui.add_space(6.0);
                let label = ui.label(i18n.t("sites-field-password")).id;
                let field = ui
                    .add(egui::TextEdit::singleline(&mut prompt.password).password(true))
                    .labelled_by(label);
                let entered =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t("action-connect")).clicked() || entered {
                        decision = Some(Some(prompt.password.clone()));
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        decision = Some(None);
                    }
                });
            });
        if let Some(answer) = decision {
            self.answer_proxy_password(answer.as_deref());
        }
    }

    /// Answers the question about a site's password: `None` gives up.
    pub fn answer_password(&mut self, answer: Option<(String, String)>) {
        let Some(prompt) = self.password_prompt.take() else {
            return;
        };
        let (Some((user, password)), Some(entry)) =
            (answer, self.profile.book.site(&prompt.site).cloned())
        else {
            return;
        };
        // "Prompt for password" remembers it until the application closes.
        self.session_passwords
            .insert(prompt.site.clone(), password.clone());
        let credentials = Credentials {
            user: Some(user),
            password: Some(password),
            ..Credentials::default()
        };
        self.connect_with(prompt.pane, &entry, credentials);
    }

    /// Whether a site's password is being asked for.
    #[must_use]
    pub fn asks_for_password(&self) -> bool {
        self.password_prompt.is_some()
    }

    /// Whether the master password is being asked for.
    #[must_use]
    pub fn asks_for_master_password(&self) -> bool {
        self.vault_prompt.is_some()
    }

    /// Asks for the master password: to unlock the vault, to create it when
    /// there is none, or to change whether the system remembers it.
    pub fn open_vault_prompt(&mut self) {
        self.ask_master_password(None);
    }

    fn ask_master_password(&mut self, then: Option<(PaneId, String)>) {
        self.vault_prompt = Some(VaultPrompt {
            remember: self.profile.settings.general.unlock_from_keyring,
            then,
            ..VaultPrompt::default()
        });
    }

    /// Ticks or clears "remember in the system's credential store" in the
    /// question about the master password.
    pub fn set_remember_master_password(&mut self, remember: bool) {
        if let Some(prompt) = &mut self.vault_prompt {
            prompt.remember = remember;
        }
    }

    /// Answers the question about the master password: unlocks the vault,
    /// or creates it when there is none, then carries on with whatever was
    /// waiting for it. `None` gives up.
    pub fn answer_master_password(&mut self, answer: Option<&str>) {
        let Some(mut prompt) = self.vault_prompt.take() else {
            return;
        };
        let Some(password) = answer else {
            // Without the vault the site's own password can still be typed.
            if let Some((pane, id)) = prompt.then
                && let Some(entry) = self.profile.book.site(&id).cloned()
            {
                self.ask_password(pane, &entry);
            }
            return;
        };
        let creating = matches!(self.profile.vault, VaultState::Absent);
        let outcome = if password.is_empty() {
            Err(self.i18n.t("vault-empty"))
        } else if creating {
            self.profile
                .create_vault(password)
                .map_err(|error| error.to_string())
        } else {
            self.profile
                .unlock(password)
                .map_err(|_| self.i18n.t("vault-wrong"))
        };
        match outcome {
            Ok(()) => {
                // Leaving the password with the system is a convenience: if
                // the system refuses, the vault is open all the same.
                let wanted = prompt.remember.then_some(password);
                let changed = prompt.remember != self.profile.settings.general.unlock_from_keyring;
                if (changed || prompt.remember)
                    && let Err(error) = self.profile.remember_master_password(wanted)
                {
                    self.notice = Some(error.to_string());
                }
                // The site being edited can now show its stored password.
                let selection = self.site_manager.selection.clone();
                if self
                    .site_manager
                    .draft
                    .as_ref()
                    .is_some_and(|draft| !draft.is_dirty())
                {
                    self.site_manager.select(&self.profile, selection);
                }
                if let Some((pane, id)) = prompt.then {
                    self.connect_site(pane, &id);
                }
            }
            Err(message) => {
                prompt.error = Some(message);
                prompt.password.clear();
                prompt.repeat.clear();
                self.vault_prompt = Some(prompt);
            }
        }
    }

    /// Transfers what is selected in the active pane to the other one.
    pub fn transfer_selection(&mut self) {
        let from = self.active;
        let view = self.pane_mut(from);
        let names: Vec<Vec<u8>> = view
            .selected
            .iter()
            .filter_map(|index| view.rows.get(*index))
            .map(|row| row.raw_name.clone())
            .collect();
        if names.is_empty() {
            // Nothing selected: FlashFXP's "Transfer" works through the queue.
            self.send(Request::Start);
        } else {
            self.send(Request::Transfer { from, names });
        }
    }

    /// FlashFXP "Queue selected": queues what is selected without starting.
    pub fn queue_selection(&mut self) {
        let from = self.active;
        let view = self.pane_mut(from);
        let names: Vec<Vec<u8>> = view
            .selected
            .iter()
            .filter_map(|index| view.rows.get(*index))
            .map(|row| row.raw_name.clone())
            .collect();
        if !names.is_empty() {
            self.send(Request::Enqueue { from, names });
        }
    }

    fn selected(&mut self, pane: PaneId) -> Vec<(Vec<u8>, String)> {
        let view = self.pane_mut(pane);
        view.selected
            .iter()
            .filter_map(|index| view.rows.get(*index))
            .map(|row| (row.raw_name.clone(), row.name.clone()))
            .collect()
    }

    /// Deletes what is selected in a pane: at once, or after asking, as
    /// FlashFXP's "Confirmations: Delete files/folders" says.
    pub fn ask_delete(&mut self, pane: PaneId) {
        let names = self.selected(pane);
        if names.is_empty() {
            return;
        }
        self.file_prompt = Some(FilePrompt::Delete { pane, names });
        if !self.profile.settings.confirmations.delete {
            self.answer_file_prompt(true);
        }
    }

    /// Asks for the new name of the entry selected in a pane.
    pub fn ask_rename(&mut self, pane: PaneId) {
        if let Some((from, shown)) = self.selected(pane).into_iter().next() {
            self.file_prompt = Some(FilePrompt::Rename {
                pane,
                from,
                to: shown,
            });
        }
    }

    /// Asks for the name of a new folder in a pane.
    pub fn ask_new_folder(&mut self, pane: PaneId) {
        self.file_prompt = Some(FilePrompt::NewFolder {
            pane,
            name: String::new(),
        });
    }

    /// What is being asked about the files of a pane, if anything.
    #[must_use]
    pub fn file_prompt(&self) -> Option<&FilePrompt> {
        self.file_prompt.as_ref()
    }

    /// Changes what is typed in the question about a name.
    pub fn type_in_file_prompt(&mut self, text: &str) {
        match &mut self.file_prompt {
            Some(FilePrompt::Rename { to, .. }) => text.clone_into(to),
            Some(FilePrompt::NewFolder { name, .. }) => text.clone_into(name),
            _ => {}
        }
    }

    /// Answers the question about the files of a pane: goes ahead, or
    /// gives up. A name left blank, or unchanged, is giving up.
    pub fn answer_file_prompt(&mut self, go_ahead: bool) {
        let Some(prompt) = self.file_prompt.take() else {
            return;
        };
        if !go_ahead {
            return;
        }
        match prompt {
            FilePrompt::Delete { pane, names } => self.send(Request::Delete {
                pane,
                names: names.into_iter().map(|(raw, _)| raw).collect(),
            }),
            FilePrompt::Rename { pane, from, to } => {
                let to = to.trim();
                if !to.is_empty() && to.as_bytes() != from.as_slice() {
                    self.send(Request::Rename {
                        pane,
                        from,
                        to: to.as_bytes().to_vec(),
                    });
                }
            }
            FilePrompt::NewFolder { pane, name } => {
                let name = name.trim();
                if !name.is_empty() {
                    self.send(Request::MakeFolder {
                        pane,
                        name: name.as_bytes().to_vec(),
                    });
                }
            }
        }
    }

    /// Sends what is in the raw command line to the active pane's site.
    pub fn send_raw_command(&mut self) {
        let line = std::mem::take(&mut self.raw_command);
        let line = line.trim();
        if !line.is_empty() {
            self.send(Request::Raw {
                pane: self.active,
                line: line.to_owned(),
            });
        }
    }

    /// The queue and the log, with the raw command line under the log.
    fn lower_panel(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        use lightfxp_config::choices::{Orientation, VerticalPosition};
        // FlashFXP "View > Status Window" and "View > Queue Window".
        let interface = &self.profile.settings.interface;
        let (show_log, show_queue) = (interface.show_status, interface.show_queue);
        if !show_log && !show_queue {
            return;
        }
        let display = self.display();
        let log_options = (interface.log_timestamps, interface.log_side_tags);
        let under_queue =
            self.graph_place() == Some(lightfxp_config::choices::GraphPosition::UnderQueue);
        // FlashFXP "Fonts: Queue Window" and "Auto size queue list columns".
        let queue_look = (
            display,
            theme::font_size(&self.profile.settings.fonts.queue),
            self.profile.settings.file_browser.autosize_queue_columns,
        );
        let mut send_raw = false;
        let mut queue_actions = Vec::new();
        // FlashFXP "Position: Queue / Status" and "Layout: Queue / Status".
        let lower = if interface.queue_position == VerticalPosition::Top {
            egui::Panel::top("lower_above")
        } else {
            egui::Panel::bottom("lower")
        };
        let one_above_the_other = interface.queue_and_status == Orientation::Vertical;
        lower
            .resizable(true)
            .default_size(250.0)
            .min_size(110.0)
            .show(ui, |ui| {
                if show_log && show_queue {
                    let log = if one_above_the_other {
                        egui::Panel::bottom("log_below")
                            .default_size(ui.available_height() * 0.5)
                            .min_size(60.0)
                    } else {
                        egui::Panel::right("log")
                            .default_size(ui.available_width() * 0.42)
                            .min_size(200.0)
                    };
                    log.frame(egui::Frame::central_panel(ui.style()))
                        .resizable(true)
                        .show(ui, |ui| send_raw = self.log_panel(ui, palette, log_options));
                    egui::CentralPanel::default().show(ui, |ui| {
                        if under_queue {
                            self.graph_panel(ui, "graph_under_queue");
                        }
                        queue_actions = queue::show(
                            ui,
                            &self.queue,
                            &self.queue_selected,
                            &self.i18n,
                            palette,
                            queue_look,
                        );
                    });
                } else if show_log {
                    send_raw = self.log_panel(ui, palette, log_options);
                } else {
                    if under_queue {
                        self.graph_panel(ui, "graph_under_queue");
                    }
                    queue_actions = queue::show(
                        ui,
                        &self.queue,
                        &self.queue_selected,
                        &self.i18n,
                        palette,
                        queue_look,
                    );
                }
            });
        if send_raw {
            self.send_raw_command();
        }
        for action in queue_actions {
            self.queue_action(action);
        }
    }

    /// The log, with the raw command line under it when the preferences
    /// ask for one. Returns whether a command was entered.
    fn log_panel(&mut self, ui: &mut egui::Ui, palette: &Palette, options: (bool, bool)) -> bool {
        let mut entered = false;
        if self.graph_place() == Some(lightfxp_config::choices::GraphPosition::UnderStatus) {
            self.graph_panel(ui, "graph_under_status");
        }
        // FlashFXP "View > Raw Command Line".
        if self.profile.settings.interface.show_raw_command_line {
            egui::Panel::bottom("raw_command_line").show(ui, |ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.raw_command)
                        .hint_text(self.i18n.t("raw-command-hint"))
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                entered =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            });
        }
        let text_size = theme::font_size(&self.profile.settings.fonts.status);
        log::show(
            ui,
            &self.log,
            &self.i18n,
            palette,
            options,
            text_size,
            &mut self.log_view,
        );
        entered
    }

    /// Enters a folder of a pane by its name, or `..` for the one above.
    /// With synchronized browsing the other pane makes the same move, if
    /// it has a folder of that name: one that has not stays where it is.
    pub fn browse(&mut self, pane: PaneId, name: Vec<u8>) {
        if self.synchronized_browsing {
            let other = pane.other();
            let view = self.pane_mut(other);
            let can_follow = view.security != Security::Offline
                && (name == b".."
                    || view.rows.iter().any(|row| {
                        row.kind != FileKind::File && row.raw_name.eq_ignore_ascii_case(&name)
                    }));
            if can_follow {
                // By the name the other pane has it under, whatever its case.
                let theirs = view
                    .rows
                    .iter()
                    .find(|row| row.raw_name.eq_ignore_ascii_case(&name))
                    .map_or_else(|| name.clone(), |row| row.raw_name.clone());
                self.send(Request::ChangeDirectory {
                    pane: other,
                    path: theirs,
                });
            }
        }
        self.send(Request::ChangeDirectory { pane, path: name });
    }

    /// FlashFXP "Compare Folders": selects in each pane what the other pane
    /// does not have as it is.
    pub fn compare_folders(&mut self) {
        let (left, right) = model::differences(&self.left.rows, &self.right.rows);
        self.left.selected = left;
        self.right.selected = right;
    }

    /// Runs a custom command of the Commands menu on the active pane. One
    /// that asks something asks first.
    pub fn run_command(&mut self, index: usize) {
        let Some(command) = self.profile.commands.commands.get(index) else {
            return;
        };
        let questions = lightfxp_config::commands::questions(&command.command);
        if questions.is_empty() {
            self.execute_command(index, Vec::new());
        } else {
            self.command_prompt = Some(CommandPrompt {
                index,
                name: command.name.clone(),
                answers: vec![String::new(); questions.len()],
                questions,
            });
        }
    }

    /// What the custom command waiting for answers asks, if one is.
    #[must_use]
    pub fn command_questions(&self) -> Option<&[String]> {
        self.command_prompt
            .as_ref()
            .map(|prompt| prompt.questions.as_slice())
    }

    /// Answers the questions of a custom command, in order: `None` gives up.
    pub fn answer_command(&mut self, answers: Option<Vec<String>>) {
        if let (Some(prompt), Some(answers)) = (self.command_prompt.take(), answers) {
            self.execute_command(prompt.index, answers);
        }
    }

    /// Works out what a custom command does with what is selected, and
    /// asks the engine for each step in order.
    fn execute_command(&mut self, index: usize, answers: Vec<String>) {
        use lightfxp_config::commands::{Context, Item, Step, plan};
        let Some(command) = self.profile.commands.commands.get(index) else {
            return;
        };
        let text = command.command.clone();
        let mut pane = self.active;
        let view = self.pane_mut(pane);
        let context = Context {
            items: view
                .selected
                .iter()
                .filter_map(|index| view.rows.get(*index))
                .map(|row| {
                    // The owner column holds "owner group".
                    let mut parts = row.owner.splitn(2, ' ');
                    Item {
                        name: row.name.clone(),
                        owner: parts.next().unwrap_or_default().to_owned(),
                        group: parts.next().unwrap_or_default().to_owned(),
                    }
                })
                .collect(),
            path: view.path.clone(),
            answers,
            ..Context::default()
        };
        let steps = match plan(&text, &context) {
            Ok(steps) => steps,
            Err(error) => {
                self.notice = Some(error.to_string());
                return;
            }
        };
        self.notice = None;
        for step in steps {
            let unsupported = match step {
                Step::Send(line) => {
                    self.send(Request::Raw { pane, line });
                    None
                }
                Step::Delay(pause) => {
                    self.send(Request::Wait(pause));
                    None
                }
                Step::List(_) => {
                    self.send(Request::Refresh { pane });
                    None
                }
                Step::ChangeDirectory(path) => {
                    self.send(Request::ChangeDirectory {
                        pane,
                        path: path.into_bytes(),
                    });
                    None
                }
                Step::Switch => {
                    pane = pane.other();
                    None
                }
                Step::Compare => {
                    self.compare_folders();
                    None
                }
                Step::Window(_) => Some("&window"),
                Step::ListToWindow(_) => Some("&list"),
            };
            if let Some(step) = unsupported {
                let text = self
                    .i18n
                    .t_with("commands-unsupported", &[("step", step.into())]);
                self.log.push(LogLine {
                    side: LogSide::App,
                    kind: LogKind::Info,
                    text,
                    time: clock(),
                });
            }
        }
    }

    /// Opens the editor of the custom commands on a copy of them.
    pub fn open_commands_editor(&mut self) {
        self.commands_editor = Some(self.profile.commands.commands.clone());
    }

    /// Replaces the custom commands and writes them to disk. Commands
    /// without a name or without a text are left out.
    pub fn save_commands(&mut self, commands: Vec<lightfxp_config::CustomCommand>) {
        self.profile.commands.commands = commands
            .into_iter()
            .filter(|command| !command.name.trim().is_empty() && !command.command.trim().is_empty())
            .collect();
        if let Err(error) = self.profile.save_commands() {
            self.notice = Some(error.to_string());
        }
    }

    /// The question window of a custom command, and the editor of them all.
    fn command_windows(&mut self, ctx: &egui::Context) {
        let i18n = &self.i18n;
        if let Some(prompt) = &mut self.command_prompt {
            let mut decision = None;
            egui::Window::new(&prompt.name)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("command_questions")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            for (question, answer) in
                                prompt.questions.iter().zip(&mut prompt.answers)
                            {
                                let label = ui.label(question).id;
                                ui.add(egui::TextEdit::singleline(answer).desired_width(260.0))
                                    .labelled_by(label);
                                ui.end_row();
                            }
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(i18n.t("commands-run")).clicked() {
                            decision = Some(Some(prompt.answers.clone()));
                        }
                        if ui.button(i18n.t("action-cancel")).clicked() {
                            decision = Some(None);
                        }
                    });
                });
            if let Some(answers) = decision {
                self.answer_command(answers);
            }
        }

        let i18n = &self.i18n;
        let Some(commands) = &mut self.commands_editor else {
            return;
        };
        let mut open = true;
        let (mut save, mut cancel) = (false, false);
        egui::Window::new(i18n.t("commands-title"))
            .open(&mut open)
            .collapsible(false)
            .default_size([760.0, 480.0])
            .show(ctx, |ui| {
                egui::Panel::bottom("commands_buttons").show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        save = ui.button(i18n.t("action-save")).clicked();
                        cancel = ui.button(i18n.t("action-cancel")).clicked();
                        if ui.button(i18n.t("commands-add")).clicked() {
                            commands.push(lightfxp_config::CustomCommand::default());
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut remove = None;
                        for (index, command) in commands.iter_mut().enumerate() {
                            ui.group(|ui| {
                                if command_fields(ui, command, index, i18n) {
                                    remove = Some(index);
                                }
                            });
                        }
                        if let Some(index) = remove {
                            commands.remove(index);
                        }
                    });
            });
        if save {
            if let Some(commands) = self.commands_editor.take() {
                self.save_commands(commands);
            }
        } else if cancel || !open {
            self.commands_editor = None;
        }
    }

    /// Opens the key manager.
    pub fn open_key_manager(&mut self) {
        self.key_manager = Some(KeyManager::default());
    }

    /// What the key manager last had to say.
    #[must_use]
    pub fn key_manager_message(&self) -> Option<&str> {
        self.key_manager.as_ref()?.message.as_deref()
    }

    /// Keeps a private key in the vault under a name. A name that is
    /// taken is refused: a key is never replaced by another silently.
    fn keep_key(&mut self, name: &str, made: Result<String, lightfxp_sftp::SftpError>) -> bool {
        let name = name.trim();
        let message = if name.is_empty() {
            Err(self.i18n.t("keys-no-name"))
        } else if self.profile.key_names().iter().any(|known| known == name) {
            Err(self.i18n.t("keys-name-taken"))
        } else {
            made.map_err(|error| error.to_string()).and_then(|private| {
                self.profile
                    .set_secret(&format!("key/{name}"), &private)
                    .map_err(|error| error.to_string())
            })
        };
        let kept = message.is_ok();
        let text = match message {
            Ok(()) => self
                .i18n
                .t_with("keys-done", &[("name", name.to_owned().into())]),
            Err(text) => text,
        };
        if let Some(window) = &mut self.key_manager {
            window.message = Some(text);
        }
        kept
    }

    /// Makes a new key of a kind and keeps it in the vault under a name.
    /// Returns whether it did.
    pub fn generate_key(&mut self, name: &str, kind: lightfxp_sftp::keys::KeyKind) -> bool {
        if !self.profile.vault_is_open() {
            return false;
        }
        let made = lightfxp_sftp::keys::generate(kind, name.trim());
        self.keep_key(name, made)
    }

    /// Reads a key file written by OpenSSH or `PuTTY`, unlocking it with
    /// its passphrase if it has one, and keeps it in the vault under a
    /// name. Returns whether it did.
    pub fn import_key(&mut self, name: &str, file: &str, passphrase: &str) -> bool {
        if !self.profile.vault_is_open() {
            return false;
        }
        let read = std::fs::read_to_string(file.trim())
            .map_err(|error| lightfxp_sftp::SftpError::Key(format!("{}: {error}", file.trim())))
            .and_then(|text| lightfxp_sftp::keys::import(&text, Some(passphrase)));
        self.keep_key(name, read)
    }

    /// Forgets a key. Sites that name it will say it is missing.
    pub fn delete_key(&mut self, name: &str) {
        if let Err(error) = self.profile.set_secret(&format!("key/{name}"), "") {
            self.notice = Some(error.to_string());
        }
        if let Some(window) = &mut self.key_manager
            && window
                .public
                .as_ref()
                .is_some_and(|(shown, _)| shown == name)
        {
            window.public = None;
        }
    }

    /// The public half of a key, as a line for a server's authorized keys.
    #[must_use]
    pub fn public_key(&self, name: &str) -> Option<String> {
        let private = self.profile.secret(&format!("key/{name}"))?;
        lightfxp_sftp::keys::describe(&private)
            .ok()
            .map(|info| info.public)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the list, then the form, then what was clicked"
    )]
    fn key_manager_window(&mut self, ctx: &egui::Context) {
        use lightfxp_sftp::keys::KeyKind;
        if self.key_manager.is_none() {
            return;
        }
        let names = self.profile.key_names();
        let described: Vec<(String, String)> = names
            .iter()
            .map(|name| {
                let about = self
                    .profile
                    .secret(&format!("key/{name}"))
                    .and_then(|private| lightfxp_sftp::keys::describe(&private).ok())
                    .map_or_else(String::new, |info| {
                        format!("{}  {}", info.algorithm, info.fingerprint)
                    });
                (name.clone(), about)
            })
            .collect();
        let vault_open = self.profile.vault_is_open();
        let i18n = &self.i18n;
        let Some(window) = &mut self.key_manager else {
            return;
        };
        let mut open = true;
        let (mut generate, mut import, mut delete, mut show) = (false, false, None, None);
        egui::Window::new(i18n.t("keys-title"))
            .open(&mut open)
            .collapsible(false)
            .default_width(620.0)
            .show(ctx, |ui| {
                if !vault_open {
                    ui.label(i18n.t("keys-locked"));
                    return;
                }
                if described.is_empty() {
                    ui.weak(i18n.t("keys-empty"));
                }
                egui::Grid::new("key_manager_keys")
                    .num_columns(4)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for (name, about) in &described {
                            ui.strong(name);
                            ui.add(egui::Label::new(RichText::new(about).monospace()).truncate());
                            if ui.button(i18n.t("keys-show-public")).clicked() {
                                show = Some(name.clone());
                            }
                            if ui.button(i18n.t("action-delete")).clicked() {
                                delete = Some(name.clone());
                            }
                            ui.end_row();
                        }
                    });
                if let Some((name, public)) = &window.public {
                    ui.add_space(6.0);
                    ui.label(format!("{name}: {}", i18n.t("keys-public")));
                    let mut text = public.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .code_editor()
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                }
                ui.separator();
                egui::Grid::new("key_manager_new")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        let label = ui.label(i18n.t("keys-name")).id;
                        ui.add(egui::TextEdit::singleline(&mut window.name).desired_width(260.0))
                            .labelled_by(label);
                        ui.end_row();
                        let label = ui.label(i18n.t("keys-kind")).id;
                        ui.horizontal(|ui| {
                            let chosen =
                                KeyKind::ALL.get(window.kind).map_or("", |kind| kind.name());
                            egui::ComboBox::from_id_salt("key_manager_kind")
                                .selected_text(chosen)
                                .show_ui(ui, |ui| {
                                    for (index, kind) in KeyKind::ALL.iter().enumerate() {
                                        ui.selectable_value(&mut window.kind, index, kind.name());
                                    }
                                })
                                .response
                                .labelled_by(label);
                            generate = ui.button(i18n.t("keys-generate")).clicked();
                        });
                        ui.end_row();
                        let label = ui.label(i18n.t("keys-file")).id;
                        ui.add(egui::TextEdit::singleline(&mut window.file).desired_width(360.0))
                            .labelled_by(label);
                        ui.end_row();
                        let label = ui.label(i18n.t("keys-passphrase")).id;
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut window.passphrase)
                                    .password(true)
                                    .desired_width(200.0),
                            )
                            .labelled_by(label);
                            import = ui.button(i18n.t("keys-import")).clicked();
                        });
                        ui.end_row();
                    });
                if let Some(message) = &window.message {
                    ui.add_space(4.0);
                    ui.label(message);
                }
            });
        let (name, kind, file, passphrase) = (
            window.name.clone(),
            KeyKind::ALL
                .get(window.kind)
                .copied()
                .unwrap_or(KeyKind::Ed25519),
            window.file.clone(),
            window.passphrase.clone(),
        );
        if generate && self.generate_key(&name, kind) {
            self.clear_key_fields();
        }
        if import && self.import_key(&name, &file, &passphrase) {
            self.clear_key_fields();
        }
        if let Some(name) = delete {
            self.delete_key(&name);
        }
        if let Some(name) = show {
            let public = self.public_key(&name).unwrap_or_default();
            if let Some(window) = &mut self.key_manager {
                window.public = Some((name, public));
            }
        }
        if !open {
            self.key_manager = None;
        }
    }

    fn clear_key_fields(&mut self) {
        if let Some(window) = &mut self.key_manager {
            window.name.clear();
            window.file.clear();
            // A passphrase is not left lying in a text box.
            window.passphrase.clear();
        }
    }

    /// Opens the import from FlashFXP.
    pub fn open_import(&mut self) {
        self.import = Some(ImportWindow::default());
    }

    /// What the import has to say so far, line by line.
    #[must_use]
    pub fn import_report(&self) -> &[String] {
        self.import
            .as_ref()
            .map_or(&[], |window| window.report.as_slice())
    }

    /// Reads a FlashFXP data folder and says what is in it. Nothing is
    /// written anywhere.
    pub fn import_look(&mut self, folder: &str) {
        let Some(window) = &mut self.import else {
            return;
        };
        let i18n = &self.i18n;
        folder.clone_into(&mut window.folder);
        window.found = None;
        window.report.clear();
        match lightfxp_import::read_folder(std::path::Path::new(folder.trim())) {
            Ok(found) => {
                window.report.push(i18n.t_with(
                    "import-found",
                    &[
                        ("sites", found.sites.len().into()),
                        ("quick", found.quick.len().into()),
                        ("queues", found.queues.len().into()),
                    ],
                ));
                for (file, names) in &found.not_understood {
                    let list: Vec<&str> = names.keys().map(String::as_str).collect();
                    window.report.push(i18n.t_with(
                        "import-not-understood",
                        &[
                            ("file", file.clone().into()),
                            ("names", list.join(", ").into()),
                        ],
                    ));
                }
                window.report.extend(found.notes.iter().cloned());
                window.found = Some(found);
            }
            Err(error) => window.report.push(error.to_string()),
        }
    }

    /// Puts what was found into the Site Manager, the vault and the queues.
    /// FlashFXP's own files are left as they are.
    pub fn import_apply(&mut self) {
        let Some(found) = self.import.as_mut().and_then(|window| window.found.take()) else {
            return;
        };
        let mut report = Vec::new();
        let added = lightfxp_import::add_to_book(&found.sites, &mut self.profile.book);
        let limit = self.profile.settings.general.quick_connect_history as usize;
        for site in &found.quick {
            self.profile
                .book
                .remember_quick_connect(site.to_entry(), limit);
        }
        if let Err(error) = self.profile.save_sites() {
            report.push(error.to_string());
        }
        let passwords = added.passwords.len();
        if self.profile.vault_is_open() {
            for (name, password) in &added.passwords {
                if let Err(error) = self.profile.set_secret(name, password) {
                    report.push(error.to_string());
                }
            }
            report.push(self.i18n.t_with(
                "import-done",
                &[
                    ("sites", added.sites.len().into()),
                    ("passwords", passwords.into()),
                ],
            ));
        } else {
            report.push(self.i18n.t_with(
                "import-done",
                &[("sites", added.sites.len().into()), ("passwords", 0.into())],
            ));
            if passwords > 0 {
                report.push(
                    self.i18n
                        .t_with("import-no-vault", &[("passwords", passwords.into())]),
                );
            }
        }
        for (name, reason) in &added.left_out {
            report.push(self.i18n.t_with(
                "import-left-out",
                &[
                    ("name", name.clone().into()),
                    ("reason", reason.clone().into()),
                ],
            ));
        }
        // Saved queues become queue files next to LightFXP's own.
        if let Some(folder) = self
            .profile
            .store()
            .map(lightfxp_config::Store::queues_folder)
        {
            for (name, lines) in &found.queues {
                let (items, _) = lightfxp_import::queue::to_items(lines, &self.profile.book);
                let mut queue = lightfxp_engine::queue::Queue::new();
                queue.add(items, lightfxp_engine::queue::Position::Bottom);
                let stem = std::path::Path::new(name).file_stem().map_or_else(
                    || "imported".to_owned(),
                    |stem| stem.to_string_lossy().into_owned(),
                );
                let written = queue
                    .to_toml(None)
                    .map_err(|error| error.to_string())
                    .and_then(|text| {
                        std::fs::create_dir_all(&folder)
                            .and_then(|()| {
                                std::fs::write(folder.join(format!("{stem}.queue.toml")), text)
                            })
                            .map_err(|error| error.to_string())
                    });
                match written {
                    Ok(()) => report.push(
                        self.i18n
                            .t_with("import-queue-saved", &[("name", name.clone().into())]),
                    ),
                    Err(error) => report.push(error),
                }
            }
        }
        report.push(self.i18n.t("import-warning"));
        // What the Site Manager shows is what the book now holds.
        self.site_manager.select_something(&self.profile);
        if let Some(window) = &mut self.import {
            window.report = report;
        }
    }

    /// The window of the import from FlashFXP.
    fn import_window(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.import else {
            return;
        };
        let i18n = &self.i18n;
        let mut open = true;
        let mut look = false;
        let mut go = false;
        egui::Window::new(i18n.t("import-title"))
            .open(&mut open)
            .collapsible(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                let label = ui.label(i18n.t("import-folder")).id;
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut window.folder).desired_width(400.0))
                        .labelled_by(label);
                    look = ui.button(i18n.t("import-look")).clicked();
                });
                ui.add_space(6.0);
                for line in &window.report {
                    ui.label(line);
                }
                ui.add_space(6.0);
                ui.add_enabled_ui(window.found.is_some(), |ui| {
                    go = ui.button(i18n.t("import-go")).clicked();
                });
            });
        if look {
            let folder = window.folder.clone();
            self.import_look(&folder);
        }
        if go {
            self.import_apply();
        }
        if !open {
            self.import = None;
        }
    }

    /// The window for [`FilePrompt`].
    fn file_prompt_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &mut self.file_prompt else {
            return;
        };
        let i18n = &self.i18n;
        // What is deleted on this computer goes to the bin, or for good.
        let to_bin = self.has_bin && self.profile.settings.file_browser.delete_to_bin;
        let (left_local, right_local) = (
            self.left.security == Security::Local,
            self.right.security == Security::Local,
        );
        let (title, go, label) = match prompt {
            FilePrompt::Delete { .. } => ("action-delete", "action-delete", ""),
            FilePrompt::Rename { .. } => ("action-rename", "action-rename", "files-rename-label"),
            FilePrompt::NewFolder { .. } => {
                ("action-new-folder", "action-ok", "files-new-folder-label")
            }
        };
        let mut decision = None;
        egui::Window::new(i18n.t(title))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                let mut entered = false;
                match prompt {
                    FilePrompt::Delete { names, pane } => {
                        let local = match pane {
                            PaneId::Left => left_local,
                            PaneId::Right => right_local,
                        };
                        let question =
                            match names.as_slice() {
                                [(_, only)] => i18n
                                    .t_with("files-delete-one", &[("name", only.clone().into())]),
                                many => i18n
                                    .t_with("files-delete-many", &[("count", many.len().into())]),
                            };
                        ui.label(question);
                        ui.weak(i18n.t(if local && to_bin {
                            "files-delete-bin"
                        } else {
                            "files-delete-note"
                        }));
                    }
                    FilePrompt::Rename { to: text, .. }
                    | FilePrompt::NewFolder { name: text, .. } => {
                        let label = ui.label(i18n.t(label)).id;
                        let field = ui
                            .add(egui::TextEdit::singleline(text).desired_width(360.0))
                            .labelled_by(label);
                        entered = field.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        if !field.has_focus() && !entered {
                            field.request_focus();
                        }
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t(go)).clicked() || entered {
                        decision = Some(true);
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some(go_ahead) = decision {
            self.answer_file_prompt(go_ahead);
        }
    }

    /// Lets the endings that act on the system (turn off, log off, sleep,
    /// hibernate) be carried out. The program itself asks for this when it
    /// starts; nothing else does, so that nothing but a real run can turn
    /// a computer off.
    pub fn allow_power_actions(&mut self) {
        self.power = crate::power::run;
    }

    /// The queue ended with something to do: at once, or after a
    /// countdown that can be stopped, as FlashFXP's "Show confirmation"
    /// says. Disconnecting needs neither: the engine has done it.
    fn queue_ended(&mut self, action: OnComplete) {
        if matches!(action, OnComplete::Idle | OnComplete::Disconnect) {
            return;
        }
        if self.profile.settings.transfer.confirm_completion_action {
            let when = std::time::Instant::now() + COMPLETION_COUNTDOWN;
            self.completion = Some((action, when));
        } else {
            self.carry_out(action);
        }
    }

    /// Whether the window is about to close because a queue ended with
    /// "quit" (or was allowed to after its countdown).
    #[must_use]
    pub const fn is_quitting(&self) -> bool {
        self.quit_when_possible || self.exit_confirmed
    }

    /// The ending that is waiting for its countdown, if any.
    #[must_use]
    pub fn pending_completion(&self) -> Option<OnComplete> {
        self.completion.map(|(action, _)| action)
    }

    /// Answers the countdown: carry the ending out now, or not at all.
    pub fn answer_completion(&mut self, go_ahead: bool) {
        if let Some((action, _)) = self.completion.take()
            && go_ahead
        {
            self.carry_out(action);
        }
    }

    fn carry_out(&mut self, action: OnComplete) {
        match action {
            OnComplete::Idle | OnComplete::Disconnect => {}
            OnComplete::Quit => self.quit_when_possible = true,
            system => {
                if let Err(reason) = (self.power)(system) {
                    self.notice = Some(reason);
                }
            }
        }
    }

    fn completion_window(&mut self, ctx: &egui::Context) {
        let Some((action, when)) = self.completion else {
            return;
        };
        let left = when.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return self.answer_completion(true);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let name = self.i18n.t(schedule::ending_key(action));
        let mut decision = None;
        egui::Window::new(self.i18n.t("completion-title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(self.i18n.t_with(
                    "completion-question",
                    &[
                        ("action", name.into()),
                        ("seconds", (left.as_secs() + 1).into()),
                    ],
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("completion-now")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some(go_ahead) = decision {
            self.answer_completion(go_ahead);
        }
    }

    fn login_message_window(&mut self, ctx: &egui::Context) {
        let Some((site, said)) = &self.login_message else {
            return;
        };
        let mut open = true;
        let mut close = false;
        egui::Window::new(
            self.i18n
                .t_with("login-message-title", &[("site", site.clone().into())]),
        )
        .open(&mut open)
        .collapsible(false)
        .default_width(520.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(said).monospace()).wrap());
                });
            ui.add_space(6.0);
            close = ui.button(self.i18n.t("action-close")).clicked();
        });
        if close || !open {
            self.login_message = None;
        }
    }

    /// FlashFXP "Taskbar Caption": what the window is called now. While a
    /// file moves, the caption of the preferences for that kind of
    /// transfer; otherwise the program's name, after the site's if
    /// "Screen reader friendly taskbar caption" is on.
    #[must_use]
    pub fn caption(&self) -> String {
        let brand = self.i18n.t("app-title");
        let settings = &self.profile.settings;
        let moving = self.queue.iter().find_map(|item| match item.state {
            QueueState::Active {
                progress,
                bytes_per_second,
                ..
            } if self.queue_running => Some((item, progress, bytes_per_second)),
            _ => None,
        });
        let Some((item, progress, speed)) = moving else {
            let on_a_site =
                |view: &Pane| matches!(view.security, Security::Plain | Security::Encrypted(_));
            let active = match self.active {
                PaneId::Left => &self.left,
                PaneId::Right => &self.right,
            };
            return if settings.behaviour.screen_reader_caption && on_a_site(active) {
                format!("{} - {brand}", active.title)
            } else {
                brand
            };
        };
        let waiting = |folders: bool| {
            self.queue
                .iter()
                .filter(|other| other.state.is_live() && other.folder == folders)
                .count()
        };
        // What is left of this file, and of everything that waits.
        let fraction_left = f64::from((1.0 - progress).clamp(0.0, 1.0));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "an estimate in whole bytes of a non-negative amount"
        )]
        let left_of_this = item.size.map(|size| (size as f64 * fraction_left) as u64);
        let left_of_others: u64 = self
            .queue
            .iter()
            .filter(|other| other.id != item.id && other.state == QueueState::Pending)
            .filter_map(|other| other.size)
            .sum();
        let seconds = |bytes: u64| (speed > 0).then(|| bytes / speed);
        let (from_site, to_site) = match item.kind {
            QueueKind::Download => (item.source.clone(), String::new()),
            QueueKind::Upload => (String::new(), item.target.clone()),
            QueueKind::SiteToSite => (item.source.clone(), item.target.clone()),
            QueueKind::Copy | QueueKind::Action => (String::new(), String::new()),
        };
        let facts = crate::caption::Facts {
            files: waiting(false),
            folders: waiting(true),
            speed: self.display().speed(speed),
            progress: format!("{:.0}%", progress * 100.0),
            name: item.name.clone(),
            elapsed: self.queue_started.map(|since| since.elapsed().as_secs()),
            remaining: left_of_this.and_then(seconds),
            queue_remaining: left_of_this.and_then(|this| seconds(this + left_of_others)),
            site: if to_site.is_empty() {
                from_site.clone()
            } else {
                to_site.clone()
            },
            from_site,
            to_site,
        };
        let template = if item.kind == QueueKind::SiteToSite {
            &settings.transfer.caption_site_to_site
        } else {
            &settings.transfer.caption_transfer
        };
        let written = crate::caption::fill(template, &facts);
        if written.is_empty() { brand } else { written }
    }

    /// Where the graph is drawn, if it is shown at all: FlashFXP "View >
    /// Graph" and "Position: Transfer Graph". Under the status window or
    /// under the queue only while that one is shown; at the bottom otherwise.
    fn graph_place(&self) -> Option<lightfxp_config::choices::GraphPosition> {
        use lightfxp_config::choices::GraphPosition;
        let interface = &self.profile.settings.interface;
        if !interface.show_graph {
            return None;
        }
        Some(match interface.graph_position {
            GraphPosition::UnderStatus if interface.show_status => GraphPosition::UnderStatus,
            GraphPosition::UnderQueue if interface.show_queue => GraphPosition::UnderQueue,
            _ => GraphPosition::Bottom,
        })
    }

    /// Takes a reading of the speed once a second while the graph is
    /// shown, as FlashFXP's "Monitor" says.
    fn read_speed(&mut self, ctx: &egui::Context) {
        if !self.profile.settings.interface.show_graph {
            return;
        }
        // Nothing else may draw a frame while the graph has to move on.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let now = std::time::Instant::now();
        if self
            .graph_read_at
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_secs(1))
        {
            return;
        }
        self.graph_read_at = Some(now);
        let moment = self.speed_moment();
        self.speed_graph
            .read(self.profile.settings.graph.monitor, moment);
    }

    /// What is going on now, as the graph needs to know it.
    #[must_use]
    pub fn speed_moment(&self) -> crate::graph::Moment {
        let on_a_site =
            |view: &Pane| matches!(view.security, Security::Plain | Security::Encrypted(_));
        crate::graph::Moment {
            speed: self
                .queue
                .iter()
                .find_map(|item| match item.state {
                    QueueState::Active {
                        bytes_per_second, ..
                    } => Some(bytes_per_second),
                    _ => None,
                })
                .unwrap_or(0),
            transferring: self.queue_running,
            connected: on_a_site(&self.left) || on_a_site(&self.right),
        }
    }

    /// Draws the graph in a panel at the bottom of `ui`.
    fn graph_panel(&self, ui: &mut egui::Ui, id: &'static str) {
        let display = self.display();
        egui::Panel::bottom(id)
            .resizable(true)
            .default_size(86.0)
            .min_size(40.0)
            .show(ui, |ui| {
                crate::ui::graph::show(
                    ui,
                    &self.speed_graph,
                    &self.profile.settings.graph,
                    &self.i18n,
                    display,
                    theme::font_size(&self.profile.settings.fonts.graph),
                );
            });
    }

    /// Gives the window its caption when that changed, and brings it to
    /// the front when a connection asked for that.
    fn follow_window(&mut self, ctx: &egui::Context) {
        let caption = self.caption();
        if caption != self.caption_shown {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(caption.clone()));
            self.caption_shown = caption;
        }
        if std::mem::take(&mut self.focus_pending) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // FlashFXP "Use single color application icon": otherwise the icon
        // says what the program is doing, and is given again when that changes.
        let wanted = if self.profile.settings.behaviour.single_colour_icon {
            crate::icon::Shown::Plain
        } else {
            crate::icon::Shown::Saying(self.activity())
        };
        if self.icon_shown != Some(wanted)
            && let Ok(icon) = eframe::icon_data::from_png_bytes(WINDOW_ICON)
        {
            let rgba = match wanted {
                crate::icon::Shown::Saying(activity) => {
                    crate::icon::with_dot(&icon.rgba, icon.width, icon.height, activity.colour())
                }
                crate::icon::Shown::Plain => icon.rgba,
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(
                egui::IconData {
                    rgba,
                    width: icon.width,
                    height: icon.height,
                },
            ))));
            self.icon_shown = Some(wanted);
        }
    }

    /// FlashFXP "Queue > Schedule At..": opens the window that says when
    /// the queue is to start by itself.
    pub fn open_schedule(&mut self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        self.schedule_window = Some(ScheduleWindow::new(now));
    }

    /// Does what was asked for in the schedule window. Something typed
    /// there that cannot be used is said in the window instead.
    pub fn schedule_action(&mut self, action: ScheduleAction) {
        let Some(window) = &mut self.schedule_window else {
            return;
        };
        match action {
            ScheduleAction::Set => match window.schedule() {
                Ok(schedule) => {
                    window.problem = None;
                    self.send(Request::Schedule(schedule));
                }
                Err(problem) => window.problem = Some(problem),
            },
            ScheduleAction::Remove => {
                window.problem = None;
                self.send(Request::Unschedule);
            }
            ScheduleAction::Close => self.schedule_window = None,
        }
    }

    fn schedule_window(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.schedule_window else {
            return;
        };
        for action in schedule::show(ctx, window, self.scheduled.as_ref(), &self.i18n) {
            self.schedule_action(action);
        }
    }

    /// FlashFXP "Tools > Server File Search": opens the window for the
    /// site of the active pane, or of the other one if only that shows a
    /// site. Without a site there is nothing to search, and that is said.
    pub fn open_search(&mut self) {
        let pane = self.pane_on_a_site();
        let Some(pane) = pane else {
            self.notice = Some(self.i18n.t("search-no-site"));
            return;
        };
        self.notice = None;
        let view = self.pane_mut(pane);
        self.search = Some(SearchWindow::new(
            pane,
            &view.title.clone(),
            &view.path.clone(),
        ));
    }

    /// Starts looking for what the search window says. Something typed
    /// there that cannot be used is said in the window instead.
    pub fn start_search(&mut self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
            });
        let counting = self.space.as_ref().is_some_and(|window| window.running);
        let Some(window) = &mut self.search else {
            return;
        };
        if window.running {
            return;
        }
        if counting {
            window.problem = Some("search-busy");
            return;
        }
        match window.criteria(now) {
            Ok(criteria) => {
                window.problem = None;
                window.hits.clear();
                window.selected.clear();
                window.ended = None;
                window.looking_in.clear();
                window.running = true;
                let pane = window.pane;
                self.send(Request::Search {
                    pane,
                    criteria: Box::new(criteria),
                });
            }
            Err(problem) => window.problem = Some(problem),
        }
    }

    /// Does what was asked for in the search window.
    pub fn search_action(&mut self, action: SearchAction) {
        let Some(window) = &self.search else {
            return;
        };
        let pane = window.pane;
        match action {
            SearchAction::Start => self.start_search(),
            SearchAction::Stop => self.send(Request::StopSearch),
            SearchAction::Close => {
                if window.running {
                    self.send(Request::StopSearch);
                }
                self.search = None;
            }
            SearchAction::Queue | SearchAction::Transfer => {
                let hits = window.chosen();
                if !hits.is_empty() {
                    self.send(Request::EnqueueFound {
                        from: pane,
                        hits,
                        start: action == SearchAction::Transfer,
                    });
                }
            }
            SearchAction::GoTo(index) => {
                if let Some(hit) = window.hits.get(index) {
                    let folder = String::from_utf8_lossy(&hit.folder).into_owned();
                    self.active = pane;
                    self.go_to(pane, &folder);
                }
            }
        }
    }

    fn search_window(&mut self, ctx: &egui::Context) {
        let display = self.display();
        let Some(window) = &mut self.search else {
            return;
        };
        for action in search::show(ctx, window, &self.i18n, display) {
            self.search_action(action);
        }
    }

    /// Does what was asked for in the queue.
    pub fn queue_action(&mut self, action: QueueAction) {
        use lightfxp_engine::queue::Move;
        let selected = || self.queue_selected.iter().copied().collect::<Vec<u64>>();
        match action {
            QueueAction::Select { id, additive } => {
                if !additive {
                    self.queue_selected.clear();
                }
                if !self.queue_selected.remove(&id) {
                    self.queue_selected.insert(id);
                }
            }
            // The menu speaks of what is under the pointer.
            QueueAction::Point(id) => {
                if !self.queue_selected.contains(&id) {
                    self.queue_selected = BTreeSet::from([id]);
                }
            }
            QueueAction::Open(id) => self.open_queue_item(id),
            QueueAction::Reveal { id, target } => self.send(Request::Reveal {
                id,
                source: !target,
                target,
            }),
            QueueAction::Remove => self.ask_remove_from_queue(),
            QueueAction::Move(shift) => self.send(Request::MoveItems {
                ids: selected(),
                how: match shift {
                    Shift::Top => Move::Top,
                    Shift::Up => Move::Up,
                    Shift::Down => Move::Down,
                    Shift::Bottom => Move::Bottom,
                },
            }),
            QueueAction::Reset => self.send(Request::ResetItems(selected())),
            QueueAction::MarkFailed => self.send(Request::MarkFailed(selected())),
            QueueAction::ResetAllFailed => self.send(Request::ResetAllFailed),
            QueueAction::ClearFailed => self.send(Request::ClearFailed),
            QueueAction::Clear => self.ask_clear_queue(),
        }
    }

    /// FlashFXP "Mouse Click: Double Click > Queue List": shows in the
    /// panes the folders the item works in, as the preferences say.
    pub fn open_queue_item(&mut self, id: u64) {
        use lightfxp_config::choices::QueueDoubleClick;
        let (source, target) = match self.profile.settings.actions.double_click_queue {
            QueueDoubleClick::Nothing => return,
            QueueDoubleClick::OpenSource => (true, false),
            QueueDoubleClick::OpenTarget => (false, true),
            QueueDoubleClick::OpenBoth => (true, true),
        };
        self.send(Request::Reveal { id, source, target });
    }

    /// Removes the selected items from the queue: at once, or after
    /// asking, as FlashFXP's "Confirmations: Delete queue items" says.
    pub fn ask_remove_from_queue(&mut self) {
        if self.queue_selected.is_empty() {
            return;
        }
        let ids = self.queue_selected.iter().copied().collect();
        self.queue_prompt = Some(QueuePrompt::Remove(ids));
        if !self.profile.settings.confirmations.delete_queue_items {
            self.answer_queue_prompt(true);
        }
    }

    /// Empties the queue: at once, or after asking, as FlashFXP's
    /// "Confirmations: Clear queue" says. An empty queue is not asked about.
    pub fn ask_clear_queue(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.queue_prompt = Some(QueuePrompt::Clear);
        if !self.profile.settings.confirmations.clear_queue {
            self.answer_queue_prompt(true);
        }
    }

    /// What is being asked about the queue, if anything.
    #[must_use]
    pub fn queue_prompt(&self) -> Option<&QueuePrompt> {
        self.queue_prompt.as_ref()
    }

    /// Answers the question about the queue. Rows of finished items are
    /// kept on screen only: they go without the engine being told.
    pub fn answer_queue_prompt(&mut self, go_ahead: bool) {
        let Some(prompt) = self.queue_prompt.take() else {
            return;
        };
        if !go_ahead {
            return;
        }
        match prompt {
            QueuePrompt::Remove(ids) => {
                self.queue
                    .retain(|item| item.state.is_live() || !ids.contains(&item.id));
                self.queue_selected.retain(|id| !ids.contains(id));
                self.send(Request::RemoveItems(ids));
            }
            QueuePrompt::Clear => {
                self.queue.retain(|item| item.state.is_live());
                self.queue_selected.clear();
                self.send(Request::ClearQueue);
            }
        }
    }

    /// Asks before removing from the queue, when the preferences say to.
    fn queue_prompt_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.queue_prompt else {
            return;
        };
        let i18n = &self.i18n;
        let (question, go) = match prompt {
            QueuePrompt::Remove(ids) => (
                i18n.t_with("queue-confirm-remove", &[("count", ids.len().into())]),
                "queue-remove",
            ),
            QueuePrompt::Clear => (i18n.t("queue-confirm-clear"), "menu-queue-clear"),
        };
        let mut decision = None;
        egui::Window::new(i18n.t("pane-queue"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.label(question);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t(go)).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some(go_ahead) = decision {
            self.answer_queue_prompt(go_ahead);
        }
    }

    /// FlashFXP "Abort": stops the transfer in progress and the queue.
    pub fn abort(&mut self) {
        self.send(Request::Abort);
    }

    /// FlashFXP "Stop queue after current transfer".
    pub fn stop_after_current(&mut self) {
        self.send(Request::StopAfterCurrent);
    }

    /// FlashFXP "Clear Queue".
    pub fn clear_queue(&mut self) {
        self.send(Request::ClearQueue);
        self.queue.retain(|item| item.state.is_live());
    }

    /// Whether a question about an existing file is waiting for an answer.
    #[must_use]
    pub fn asks_about_a_file(&self) -> Option<&str> {
        self.ask.as_ref().map(|ask| ask.name.as_str())
    }

    /// Answers the question about an existing file.
    pub fn answer_ask(&mut self, answer: Answer) {
        if self.ask.take().is_some() {
            self.send(Request::Answer(answer));
        }
    }

    /// Shows a local directory in a pane.
    pub fn open_local(&mut self, pane: PaneId, path: std::path::PathBuf) {
        self.send(Request::OpenLocal { pane, path });
    }

    /// Whether a window is up that waits for an answer.
    fn is_asking(&self) -> bool {
        self.certificate.is_some()
            || self.host_key.is_some()
            || self.encryption.is_some()
            || self.file_prompt.is_some()
            || self.queue_prompt.is_some()
            || self.queue_restore.is_some()
            || self.completion.is_some()
            || self.save_queue.is_some()
            || self.load_queue.is_some()
            || self.edit_question.is_some()
            || !self.texts.is_empty()
            || self.command_prompt.is_some()
            || self.vault_prompt.is_some()
            || self.password_prompt.is_some()
            || self.ask.is_some()
            || self.exit_question.is_some()
            || self.about_open
            || self.site_manager.open
            || self.preferences.open
    }

    /// Does what the Enter key does in the active list: with one row
    /// selected, enters it if it is a folder, and for a file does what the
    /// preferences say for a list of this kind.
    pub fn enter_pressed(&mut self) {
        let pane = self.active;
        let view = self.pane_mut(pane);
        let local = view.security == Security::Local;
        let mut selected = view.selected.iter().copied();
        let (Some(index), None) = (selected.next(), selected.next()) else {
            return;
        };
        let Some(row) = view.rows.get(index) else {
            return;
        };
        let name = row.raw_name.clone();
        if row.kind != FileKind::File {
            self.browse(pane, name);
            return;
        }
        let actions = &self.profile.settings.actions;
        let action = if local {
            actions.enter_local
        } else {
            actions.enter_remote
        };
        self.file_action(pane, action, name);
    }

    /// Does to one file what the preferences name for a double click or
    /// for the Enter key.
    fn file_action(&mut self, pane: PaneId, action: FileAction, name: Vec<u8>) {
        match action {
            FileAction::Transfer => self.send(Request::Transfer {
                from: pane,
                names: vec![name],
            }),
            FileAction::Queue => self.send(Request::Enqueue {
                from: pane,
                names: vec![name],
            }),
            FileAction::View => self.open_file(pane, &name, Purpose::View),
            FileAction::Edit => self.open_file(pane, &name, Purpose::Edit),
            // Opened with its program: a file of this computer only.
            FileAction::Execute => {
                let view = self.pane_mut(pane);
                if view.security == Security::Local {
                    let path = std::path::Path::new(&view.path)
                        .join(String::from_utf8_lossy(&name).as_ref());
                    if let Err(reason) = Opener::System.launch(&path) {
                        self.notice = Some(
                            self.i18n
                                .t_with("edits-open-failed", &[("reason", reason.into())]),
                        );
                    }
                }
            }
            FileAction::Nothing => {}
        }
    }

    /// FlashFXP "View" and "Edit": opens a file with the viewer or the
    /// editor of the preferences. A file of this computer is opened where
    /// it is; a file of a site is fetched first, and when edited watched
    /// so that what is saved can go back.
    pub fn open_file(&mut self, pane: PaneId, name: &[u8], purpose: Purpose) {
        let view = self.pane_mut(pane);
        match view.security {
            Security::Offline => {}
            Security::Local => {
                let path =
                    std::path::Path::new(&view.path).join(String::from_utf8_lossy(name).as_ref());
                self.open_with(purpose, &path, None);
            }
            Security::Plain | Security::Encrypted(_) => {
                let mut remote = view.path.clone().into_bytes();
                if !remote.ends_with(b"/") {
                    remote.push(b'/');
                }
                remote.extend_from_slice(name);
                let site = view.title.clone();
                let id = self.next_edit;
                self.next_edit += 1;
                let work = edits::work_folder(&self.profile.settings.view_edit.temporary_folder);
                let local = edits::local_copy(&work, id, &remote);
                self.work_folder.0 = Some(work);
                self.edits.push(Edit {
                    id,
                    pane,
                    site,
                    remote: remote.clone(),
                    local: local.clone(),
                    purpose,
                    state: EditState::Fetching,
                    seen: None,
                    backed_up: false,
                });
                self.send(Request::Fetch {
                    pane,
                    path: remote,
                    to: local,
                });
            }
        }
    }

    /// Opens the one file selected in a pane, to view or to edit. A folder
    /// is neither.
    pub fn open_selected(&mut self, pane: PaneId, purpose: Purpose) {
        let view = self.pane_mut(pane);
        let mut selected = view.selected.iter().copied();
        let (Some(index), None) = (selected.next(), selected.next()) else {
            return;
        };
        if let Some(row) = view
            .rows
            .get(index)
            .filter(|row| row.kind != FileKind::Folder)
        {
            let name = row.raw_name.clone();
            self.open_file(pane, &name, purpose);
        }
    }

    /// Opens a file of this computer with what the preferences name for
    /// viewing or for editing: the built-in window, or a program. `edit`
    /// is the fetched file this is about, if it is one.
    fn open_with(&mut self, purpose: Purpose, path: &std::path::Path, edit: Option<u64>) {
        let settings = &self.profile.settings.view_edit;
        let opener = Opener::of(match purpose {
            Purpose::View => &settings.viewer,
            Purpose::Edit => &settings.editor,
        });
        if opener == Opener::Internal {
            self.texts.retain(|window| window.path != path);
            self.texts
                .push(TextWindow::open(path.to_owned(), purpose == Purpose::Edit));
            return;
        }
        if let Err(reason) = opener.launch(path) {
            let message = self
                .i18n
                .t_with("edits-open-failed", &[("reason", reason.into())]);
            if let Some(edit) = self.edits.iter_mut().find(|known| Some(known.id) == edit) {
                edit.state = EditState::Failed(message.clone());
            }
            self.notice = Some(message);
        }
    }

    /// A file of a site has arrived to be viewed or edited, or has not.
    fn fetched(&mut self, to: &std::path::Path, outcome: Result<(), String>) {
        let Some(edit) = self.edits.iter_mut().find(|edit| edit.local == to) else {
            return;
        };
        let (id, purpose) = (edit.id, edit.purpose);
        match outcome {
            Ok(()) => {
                edit.seen = edits::changed_at(to);
                edit.state = EditState::Unchanged;
                if purpose == Purpose::Edit {
                    let settings = &self.profile.settings.view_edit;
                    // FlashFXP "Show the active edits window when editing a file".
                    self.edits_open |= settings.show_active_edits;
                    // FlashFXP "Remember edit history".
                    if settings.remember_history {
                        let (site, path) = (
                            edit.site.clone(),
                            String::from_utf8_lossy(&edit.remote).into_owned(),
                        );
                        self.profile.remembered.edited(&site, &path);
                        self.profile.save_remembered();
                    }
                }
                self.open_with(purpose, to, Some(id));
            }
            Err(reason) => {
                edit.state = EditState::Failed(reason.clone());
                self.notice = Some(reason);
            }
        }
    }

    /// Sends an edited file back to its site, in the place of what is
    /// there. The pane it came from has to show that site still.
    pub fn upload_edit(&mut self, id: u64) {
        let backup = self.profile.settings.view_edit.backup_before_upload;
        let Some(position) = self.edits.iter().position(|edit| edit.id == id) else {
            return;
        };
        let Some((pane, site)) = self
            .edits
            .get(position)
            .map(|edit| (edit.pane, edit.site.clone()))
        else {
            return;
        };
        let view = self.pane_mut(pane);
        let there =
            matches!(view.security, Security::Plain | Security::Encrypted(_)) && view.title == site;
        let gone = self
            .i18n
            .t_with("edits-site-gone", &[("site", site.into())]);
        let Some(edit) = self.edits.get_mut(position) else {
            return;
        };
        if edit.purpose != Purpose::Edit || edit.state == EditState::Uploading {
            return;
        }
        if !there {
            edit.state = EditState::Failed(gone);
            return;
        }
        // FlashFXP "Create a backup copy of original file on upload": what
        // is on the site is set aside once, before the first upload.
        let keep_as = (backup && !edit.backed_up).then(|| {
            let stamp = jiff::ZonedDateTime::now()
                .strftime("%Y%m%d-%H%M%S")
                .to_string();
            edits::backup_path(&edit.remote, &stamp)
        });
        edit.backed_up |= keep_as.is_some();
        edit.seen = edits::changed_at(&edit.local);
        edit.state = EditState::Uploading;
        let request = Request::PutBack {
            pane,
            from: edit.local.clone(),
            path: edit.remote.clone(),
            keep_as,
        };
        self.send(request);
    }

    /// Stops watching a fetched file and removes its copy from this computer.
    pub fn forget_edit(&mut self, id: u64) {
        let Some(position) = self.edits.iter().position(|edit| edit.id == id) else {
            return;
        };
        let edit = self.edits.remove(position);
        self.texts.retain(|window| window.path != edit.local);
        if self.edit_question == Some(id) {
            self.edit_question = None;
        }
        // The copy is in a folder of its own, which goes with it.
        if let Some(folder) = edit.local.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// Looks, twice a second at most, whether a file being edited was
    /// saved, and does what FlashFXP's "Default action on save" says:
    /// sends it, asks, or only marks it as changed.
    fn watch_edits(&mut self, ctx: &egui::Context) {
        use lightfxp_config::choices::EditOnSave;
        if !self.edits.iter().any(|edit| edit.purpose == Purpose::Edit) {
            return;
        }
        // Saved from another program: nothing here would draw a new frame.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let now = std::time::Instant::now();
        if self
            .edits_looked_at
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_millis(500))
        {
            return;
        }
        self.edits_looked_at = Some(now);
        let on_save = self.profile.settings.view_edit.on_save;
        let mut saved = Vec::new();
        for edit in &mut self.edits {
            let watched = edit.purpose == Purpose::Edit
                && !matches!(edit.state, EditState::Fetching | EditState::Uploading);
            if watched && edit.saved_since() {
                edit.seen = edits::changed_at(&edit.local);
                edit.state = EditState::Changed;
                saved.push(edit.id);
            }
        }
        for id in saved {
            match on_save {
                EditOnSave::Upload => self.upload_edit(id),
                EditOnSave::Prompt => {
                    self.edit_question.get_or_insert(id);
                }
                EditOnSave::Nothing => {}
            }
        }
    }

    /// The edited file being asked about, if any.
    #[must_use]
    pub const fn edit_question(&self) -> Option<u64> {
        self.edit_question
    }

    /// Answers the question about an edited file that was saved.
    pub fn answer_edit_question(&mut self, upload: bool) {
        if let Some(id) = self.edit_question.take()
            && upload
        {
            self.upload_edit(id);
        }
    }

    /// Does what was asked for in the window of the files being edited.
    pub fn edits_action(&mut self, action: EditsAction) {
        match action {
            EditsAction::Upload(id) => self.upload_edit(id),
            EditsAction::Open(id) => {
                if let Some(edit) = self.edits.iter().find(|edit| edit.id == id) {
                    let (purpose, local) = (edit.purpose, edit.local.clone());
                    self.open_with(purpose, &local, Some(id));
                }
            }
            EditsAction::Forget(id) => self.forget_edit(id),
            EditsAction::ClearHistory => {
                self.profile.remembered.edit_history.clear();
                self.profile.save_remembered();
            }
            EditsAction::Close => self.edits_open = false,
        }
    }

    /// The pane a tool that works on a site is for: the active one if it
    /// shows a site, else the other if that does.
    fn pane_on_a_site(&self) -> Option<PaneId> {
        let on_a_site =
            |view: &Pane| matches!(view.security, Security::Plain | Security::Encrypted(_));
        [self.active, self.active.other()]
            .into_iter()
            .find(|pane| match pane {
                PaneId::Left => on_a_site(&self.left),
                PaneId::Right => on_a_site(&self.right),
            })
    }

    /// FlashFXP "Tools > Calculate Server Space Used": opens the window
    /// for the site of the active pane, starting in the one folder
    /// selected there, or in the folder the pane shows.
    pub fn open_space(&mut self) {
        let Some(pane) = self.pane_on_a_site() else {
            self.notice = Some(self.i18n.t("search-no-site"));
            return;
        };
        self.notice = None;
        let view = self.pane_mut(pane);
        let mut selected = view.selected.iter().copied();
        let chosen = match (selected.next(), selected.next()) {
            (Some(index), None) => view
                .rows
                .get(index)
                .filter(|row| row.kind == FileKind::Folder)
                .map(|row| format!("{}/{}", view.path.trim_end_matches('/'), row.name)),
            _ => None,
        };
        let folder = chosen.unwrap_or_else(|| view.path.clone());
        self.space = Some(SpaceWindow::new(pane, &view.title.clone(), &folder));
    }

    /// Does what was asked for in the window that counts the space used.
    pub fn space_action(&mut self, action: SpaceAction) {
        let searching = self.search.as_ref().is_some_and(|window| window.running);
        let Some(window) = &mut self.space else {
            return;
        };
        match action {
            SpaceAction::Start if window.running => {}
            SpaceAction::Start if searching => window.problem = Some("search-busy"),
            SpaceAction::Start => match window.criteria() {
                Ok(criteria) => {
                    let folder = String::from_utf8_lossy(&criteria.look_in).into_owned();
                    window.begin(&folder);
                    let pane = window.pane;
                    self.send(Request::Search {
                        pane,
                        criteria: Box::new(criteria),
                    });
                }
                Err(problem) => window.problem = Some(problem),
            },
            SpaceAction::Stop => self.send(Request::StopSearch),
            SpaceAction::Close => {
                if window.running {
                    self.send(Request::StopSearch);
                }
                self.space = None;
            }
        }
    }

    fn space_window(&mut self, ctx: &egui::Context) {
        let display = self.display();
        let Some(window) = &mut self.space else {
            return;
        };
        for action in space::show(ctx, window, &self.i18n, display) {
            self.space_action(action);
        }
    }

    /// The windows of the tools: search, space used, schedule, view and edit.
    fn tool_windows(&mut self, ctx: &egui::Context) {
        self.completion_window(ctx);
        self.login_message_window(ctx);
        self.queue_file_windows(ctx);
        self.space_window(ctx);
        self.search_window(ctx);
        self.schedule_window(ctx);
        self.edit_windows(ctx);
        self.clipboard_window(ctx);
        self.update_window(ctx);
        crate::ui::help::show(ctx, &mut self.help, &self.i18n);
    }

    fn edit_windows(&mut self, ctx: &egui::Context) {
        if self.edits_open {
            let history: &[(String, String)] = if self.profile.settings.view_edit.remember_history {
                &self.profile.remembered.edit_history
            } else {
                &[]
            };
            let actions = crate::ui::edits::active(ctx, &self.edits, history, &self.i18n);
            for action in actions {
                self.edits_action(action);
            }
        }
        let asked = self
            .edit_question
            .and_then(|id| self.edits.iter().find(|edit| edit.id == id));
        match asked {
            Some(edit) => {
                if let Some(upload) = crate::ui::edits::changed_question(ctx, edit, &self.i18n) {
                    self.answer_edit_question(upload);
                }
            }
            None => self.edit_question = None,
        }
        let mut closed = Vec::new();
        for (index, window) in self.texts.iter_mut().enumerate() {
            for action in crate::ui::edits::text_window(ctx, window, index, &self.i18n) {
                match action {
                    TextAction::Save => window.save(),
                    TextAction::Close => closed.push(index),
                }
            }
        }
        for index in closed.into_iter().rev() {
            self.texts.remove(index);
        }
    }

    /// What is selected in `source` was dragged to `target` and let go.
    /// Between two folders of this computer it is moved or copied, as
    /// FlashFXP's "Local to Local" says; otherwise transferred or queued,
    /// as "Drag Drop" says.
    pub fn dropped_between(&mut self, source: PaneId, target: PaneId) {
        use lightfxp_config::choices::LocalDrop;
        let names: Vec<Vec<u8>> = self
            .selected(source)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        if names.is_empty() || self.pane_mut(target).security == Security::Offline {
            return;
        }
        let both_here = self.pane_mut(source).security == Security::Local
            && self.pane_mut(target).security == Security::Local;
        let actions = &self.profile.settings.actions;
        let request = if both_here {
            match actions.local_to_local {
                LocalDrop::Move => Request::Move {
                    from: source,
                    names,
                },
                LocalDrop::Copy => Request::Transfer {
                    from: source,
                    names,
                },
            }
        } else {
            match actions.drag_drop {
                FileAction::Transfer => Request::Transfer {
                    from: source,
                    names,
                },
                FileAction::Queue => Request::Enqueue {
                    from: source,
                    names,
                },
                // Told to do nothing, or something that is not for a drop.
                _ => return,
            }
        };
        self.send(request);
    }

    /// Files and folders were dropped on a pane from the system's file
    /// manager: transferred or queued for what the pane shows, as
    /// FlashFXP's "Drag drop from Explorer" says.
    pub fn files_dropped(&mut self, pane: PaneId, paths: Vec<std::path::PathBuf>) {
        if paths.is_empty() || self.pane_mut(pane).security == Security::Offline {
            return;
        }
        let start = match self.profile.settings.actions.drag_from_system {
            FileAction::Transfer => true,
            FileAction::Queue => false,
            _ => return,
        };
        self.active = pane;
        self.send(Request::EnqueueLocal {
            to: pane,
            paths,
            start,
        });
    }

    /// Takes what the system says was dropped on the window this frame,
    /// for the pane it was let go over.
    fn take_dropped_files(&mut self, ctx: &egui::Context) {
        let paths: Vec<std::path::PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .filter(|path| path.is_absolute())
                .collect()
        });
        if paths.is_empty() {
            return;
        }
        let over = ctx.input(|input| input.pointer.latest_pos());
        let pane = match over {
            Some(at) if self.pane_areas[0].contains(at) => PaneId::Left,
            Some(at) if self.pane_areas[1].contains(at) => PaneId::Right,
            // Where it was let go is not known: the pane being worked in.
            _ => self.active,
        };
        self.files_dropped(pane, paths);
    }

    /// Closes what a pane shows.
    pub fn disconnect(&mut self, pane: PaneId) {
        self.send(Request::Disconnect { pane });
    }

    /// Takes a pane to the folder with this path, as typing it in the
    /// pane's path box does.
    pub fn go_to(&mut self, pane: PaneId, path: &str) {
        self.send(Request::ChangeDirectory {
            pane,
            path: path.as_bytes().to_vec(),
        });
    }

    /// Does what a double click on a row does: enters a folder; for a file,
    /// what the preferences say.
    pub fn open_row(&mut self, pane: PaneId, index: usize) {
        self.apply(pane, vec![PaneAction::Open(index)]);
    }

    fn apply(&mut self, pane: PaneId, actions: Vec<PaneAction>) {
        for action in actions {
            match action {
                PaneAction::Activate => self.active = pane,
                PaneAction::Refresh => self.send(Request::Refresh { pane }),
                PaneAction::GoUp => self.browse(pane, b"..".to_vec()),
                PaneAction::GoTo(path) => self.go_to(pane, &path),
                PaneAction::Transfer => {
                    self.active = pane;
                    self.transfer_selection();
                }
                PaneAction::Queue => {
                    self.active = pane;
                    self.queue_selection();
                }
                PaneAction::Delete => self.ask_delete(pane),
                PaneAction::Rename => self.ask_rename(pane),
                PaneAction::NewFolder => self.ask_new_folder(pane),
                PaneAction::DroppedFromOther => self.dropped_between(pane.other(), pane),
                PaneAction::View => self.open_selected(pane, Purpose::View),
                PaneAction::Edit => self.open_selected(pane, Purpose::Edit),
                PaneAction::CopyUrl => {
                    let urls = self.selection_urls(pane);
                    if !urls.is_empty() {
                        self.to_clipboard = Some(urls.join("\n"));
                    }
                }
                PaneAction::ToggleHidden => self.toggle_hidden(pane),
                PaneAction::Sort(column) => self.sort_by(pane, column),
                PaneAction::ShowLocal => {
                    let path = starting_folder(&self.profile);
                    self.open_local(pane, path);
                }
                PaneAction::Connect(id) => self.connect_site(pane, &id),
                PaneAction::Disconnect => self.disconnect(pane),
                PaneAction::SiteManager => {
                    self.active = pane;
                    self.site_manager.open = true;
                }
                PaneAction::Open(index) => {
                    let Some(row) = self.pane_mut(pane).rows.get(index) else {
                        continue;
                    };
                    let name = row.raw_name.clone();
                    if row.kind == FileKind::File {
                        let local = self.pane_mut(pane).security == Security::Local;
                        let actions = &self.profile.settings.actions;
                        let action = if local {
                            actions.double_click_local
                        } else {
                            actions.double_click_remote
                        };
                        self.file_action(pane, action, name);
                    } else {
                        self.browse(pane, name);
                    }
                }
            }
        }
    }

    /// The two file panes, side by side or one above the other, and what
    /// the user did in them.
    fn file_panes(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let display = self.display();
        let marks = self.marks();
        let sites = self.prepare_panes();
        let browser = &self.profile.settings.file_browser;
        let (grid_lines, full_row_select) = (browser.grid_lines, browser.full_row_select);
        let (autosize_columns, folders_in_selection_size) = (
            browser.autosize_file_columns,
            browser.folders_in_selection_size,
        );
        let list_text_size = theme::font_size(&self.profile.settings.fonts.file_list);
        let interface = &self.profile.settings.interface;
        let (list_style, break_menu_at) = (interface.list_style, interface.break_menu_at as usize);
        // FlashFXP "View > Left / Right Folder Tree", "Layout: Folder Tree".
        let (left_tree, right_tree) = (
            interface.show_left_tree.then_some(interface.folder_tree),
            interface.show_right_tree.then_some(interface.folder_tree),
        );
        let tree_double_click = browser.tree_double_click;
        // FlashFXP "Layout: Main": the two panes side by side, or one above the other.
        let stacked = self.profile.settings.interface.panes
            == lightfxp_config::choices::Orientation::Vertical;
        let look = |i18n, tree| Look {
            i18n,
            palette,
            display,
            marks: &marks,
            sites: &sites,
            tree,
            tree_double_click,
            grid_lines,
            full_row_select,
            list_text_size,
            autosize_columns,
            folders_in_selection_size,
            list_style,
            break_menu_at,
        };
        let mut left_actions = Vec::new();
        let mut right_actions = Vec::new();
        egui::CentralPanel::default().show(ui, |ui| {
            let first = if stacked {
                egui::Panel::top("left_pane_above")
                    .default_size(ui.available_height() / 2.0)
                    .min_size(140.0)
            } else {
                egui::Panel::left("left_pane")
                    .default_size(ui.available_width() / 2.0)
                    .min_size(260.0)
            };
            let left = first
                .frame(egui::Frame::central_panel(ui.style()))
                .resizable(true)
                .show(ui, |ui| {
                    let active = self.active == PaneId::Left;
                    left_actions = file_pane::show(
                        ui,
                        "left_files",
                        &mut self.left,
                        active,
                        &look(&self.i18n, left_tree),
                    );
                });
            let right = egui::CentralPanel::default().show(ui, |ui| {
                let active = self.active == PaneId::Right;
                right_actions = file_pane::show(
                    ui,
                    "right_files",
                    &mut self.right,
                    active,
                    &look(&self.i18n, right_tree),
                );
            });
            // Where each pane is, for what is dropped on the window.
            self.pane_areas = [left.response.rect, right.response.rect];
        });
        self.apply(PaneId::Left, left_actions);
        self.apply(PaneId::Right, right_actions);
    }

    /// Draws the whole window into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.theme_installed {
            theme::install(&ctx);
            self.theme_installed = true;
        }
        theme::apply(&ctx, self.theme);
        // FlashFXP "Fonts: Application": when it changed, not at every frame.
        let text_size = theme::font_size(&self.profile.settings.fonts.application);
        if text_size != self.text_size_applied {
            theme::set_text_size(&ctx, text_size);
            self.text_size_applied = text_size;
        }
        let palette = self.palette();
        if !std::mem::take(&mut self.background_ran) {
            self.background(&ctx);
        }
        // Before anything is drawn: a key taken here is not also acted
        // upon by whatever has the focus.
        self.follow_keys(&ctx);

        egui::Panel::top("menu_bar").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status_bar").show(ui, |ui| self.status_bar(ui));
        if self.graph_place() == Some(lightfxp_config::choices::GraphPosition::Bottom) {
            self.graph_panel(ui, "graph");
        }

        self.lower_panel(ui, &palette);

        self.file_panes(ui, &palette);
        self.take_dropped_files(&ctx);
        if let Some(text) = self.to_clipboard.take() {
            ctx.copy_text(text);
        }

        let outcomes = site_manager::show(
            &ctx,
            &mut self.site_manager,
            &mut self.profile,
            &self.i18n,
            &palette,
        );
        for outcome in outcomes {
            match outcome {
                Outcome::Connect(id) => self.connect_site(self.active, &id),
                Outcome::OpenVault => self.ask_master_password(None),
            }
        }
        if preferences::show(&ctx, &mut self.preferences, &mut self.profile, &self.i18n).is_some() {
            self.settings_changed();
        }
        self.file_prompt_window(&ctx);
        self.queue_prompt_window(&ctx);
        self.tool_windows(&ctx);
        self.import_window(&ctx);
        self.key_manager_window(&ctx);
        self.command_windows(&ctx);
        self.certificate_window(&ctx);
        self.host_key_window(&ctx);
        self.encryption_window(&ctx);
        self.about_window(&ctx);
        self.vault_window(&ctx);
        self.password_window(&ctx);
        self.proxy_password_window(&ctx);
        self.ask_window(&ctx);
        self.guard_exit(&ctx);
    }

    /// What goes on whether or not the window is being drawn: the news of
    /// the engine, what follows from it, and what waits on a clock. A
    /// window that cannot be seen (another workspace, minimised, in the
    /// tray) is not drawn at all on some systems, and none of this may
    /// wait for someone to look at it. Nothing here draws anything.
    pub fn background(&mut self, ctx: &egui::Context) {
        self.take_events();
        self.follow_clipboard();
        self.follow_updates(ctx);
        self.follow_tray(ctx);
        self.follow_window(ctx);
        self.read_speed(ctx);
        self.watch_edits(ctx);
        // A countdown runs out whether or not anyone watches it.
        if let Some((_, when)) = self.completion {
            if when <= std::time::Instant::now() {
                self.answer_completion(true);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        if self.quit_when_possible {
            // FlashFXP "On Transfer Complete: Quit".
            self.quit_when_possible = false;
            self.exit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if std::mem::take(&mut self.flash_pending) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }

    /// Why closing the window now deserves a question, as FlashFXP's
    /// "Confirmations: Exit during transfer" and "Exit with non empty queue"
    /// say; `None` when it may simply close.
    #[must_use]
    pub fn reason_to_stay(&self) -> Option<&'static str> {
        let confirmations = &self.profile.settings.confirmations;
        let waiting = self
            .queue
            .iter()
            .any(|item| matches!(item.state, QueueState::Pending | QueueState::Active { .. }));
        if self.queue_running && confirmations.exit_during_transfer {
            Some("exit-during-transfer")
        } else if waiting && confirmations.exit_with_queue {
            Some("exit-with-queue")
        } else {
            None
        }
    }

    /// What is being asked about closing the window, if anything is.
    #[must_use]
    pub fn exit_question(&self) -> Option<&'static str> {
        self.exit_question
    }

    /// Someone asked to close the window. Returns whether it may close now;
    /// when not, the question is put.
    pub fn request_exit(&mut self) -> bool {
        if self.exit_confirmed {
            return true;
        }
        match self.reason_to_stay() {
            Some(reason) => {
                self.exit_question = Some(reason);
                false
            }
            None => true,
        }
    }

    /// Answers the question about closing: `true` closes whatever is going on.
    pub fn answer_exit(&mut self, exit: bool) {
        self.exit_question = None;
        self.exit_confirmed = exit;
    }

    /// Holds the window open while its closing is being asked about.
    fn guard_exit(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.viewport().close_requested()) && !self.leave() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // The queue was being saved before leaving: once it is, leave.
        if self.leaving.is_some() && self.exit_question.is_none() && self.leave() {
            self.leaving = None;
            self.saved_for_exit = true;
            self.exit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.leaving.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let Some(reason) = self.exit_question else {
            return;
        };
        let mut decision = None;
        egui::Window::new(self.i18n.t("exit-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(self.i18n.t(reason));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("exit-confirm")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some(exit) = decision {
            self.answer_exit(exit);
            if exit {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// FlashFXP "Tab key switches between file lists": with nothing being
    /// typed anywhere, Tab makes the other pane the active one.
    fn follow_keys(&mut self, ctx: &egui::Context) {
        // F1 opens the guide, wherever the keyboard is.
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.help.open = true;
        }
        if ctx.text_edit_focused() {
            return;
        }
        // FlashFXP "Keyboard: Enter Key": what Enter does with the one
        // row selected in the active list. A folder is entered whatever
        // the preferences say about files. Not while a window is asking
        // something: there Enter belongs to the window.
        if !self.is_asking()
            && ctx.memory(|memory| memory.focused().is_none())
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            self.enter_pressed();
        }
        if !self.profile.settings.behaviour.tab_switches_lists {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            self.active = self.active.other();
            // The key meant the panes, not the next button or box.
            ctx.memory_mut(|memory| {
                memory.move_focus(egui::FocusDirection::None);
                memory.stop_text_input();
            });
        }
    }

    /// Asks what to do about a file that is already at the destination.
    fn ask_window(&mut self, ctx: &egui::Context) {
        let Some(ask) = &self.ask else {
            return;
        };
        let i18n = &self.i18n;
        let mut decision = None;
        egui::Window::new(i18n.t("ask-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(i18n.t_with("ask-question", &[("name", ask.name.clone().into())]));
                ui.add_space(6.0);
                let display = self.display();
                let size = |bytes: Option<u64>| {
                    bytes.map_or_else(|| "?".to_owned(), |bytes| display.size(bytes))
                };
                ui.weak(i18n.t_with("ask-source", &[("size", size(ask.source).into())]));
                ui.weak(i18n.t_with("ask-target", &[("size", size(ask.target).into())]));
                if ask.timeout_seconds > 0 {
                    ui.weak(i18n.t_with("ask-timeout", &[("seconds", ask.timeout_seconds.into())]));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (key, answer) in [
                        ("ask-overwrite", Answer::Overwrite),
                        ("ask-resume", Answer::Resume),
                        ("ask-rename", Answer::Rename),
                        ("ask-skip", Answer::Skip),
                    ] {
                        if ui.button(i18n.t(key)).clicked() {
                            decision = Some(answer);
                        }
                    }
                });
            });
        if let Some(answer) = decision {
            self.answer_ask(answer);
        }
    }

    /// Asks for the master password, twice when it is being chosen.
    fn vault_window(&mut self, ctx: &egui::Context) {
        let palette = self.palette();
        let Some(prompt) = &mut self.vault_prompt else {
            return;
        };
        let creating = matches!(self.profile.vault, VaultState::Absent);
        let has_keeper = self.profile.has_keeper();

        let i18n = &self.i18n;
        let mut decision = None;
        let title = if creating {
            "vault-create-title"
        } else {
            "vault-unlock-title"
        };
        egui::Window::new(i18n.t(title))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if creating {
                    ui.label(i18n.t("vault-explain"));
                    ui.add_space(6.0);
                }
                egui::Grid::new("vault_prompt")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        let label = ui.label(i18n.t("vault-master-password")).id;
                        ui.add(egui::TextEdit::singleline(&mut prompt.password).password(true))
                            .labelled_by(label);
                        ui.end_row();
                        if creating {
                            let label = ui.label(i18n.t("vault-repeat")).id;
                            ui.add(egui::TextEdit::singleline(&mut prompt.repeat).password(true))
                                .labelled_by(label);
                            ui.end_row();
                        }
                    });
                if has_keeper {
                    ui.checkbox(&mut prompt.remember, i18n.t("vault-remember"));
                }
                if let Some(error) = &prompt.error {
                    ui.label(RichText::new(error).color(palette.error));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let confirm = if creating {
                        "vault-create"
                    } else {
                        "vault-unlock"
                    };
                    let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if ui.button(i18n.t(confirm)).clicked() || entered {
                        if creating && prompt.password != prompt.repeat {
                            prompt.error = Some(i18n.t("vault-mismatch"));
                        } else {
                            decision = Some(Some(prompt.password.clone()));
                        }
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        decision = Some(None);
                    }
                });
            });
        if let Some(answer) = decision {
            self.answer_master_password(answer.as_deref());
        }
    }

    /// Asks for the password of the site being connected to.
    fn password_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &mut self.password_prompt else {
            return;
        };
        let i18n = &self.i18n;
        let mut decision = None;
        egui::Window::new(i18n.t("password-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(i18n.t_with("password-question", &[("site", prompt.name.clone().into())]));
                ui.add_space(6.0);
                egui::Grid::new("password_prompt")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        if prompt.ask_user {
                            let label = ui.label(i18n.t("sites-field-user")).id;
                            ui.add(egui::TextEdit::singleline(&mut prompt.user))
                                .labelled_by(label);
                            ui.end_row();
                        }
                        let label = ui.label(i18n.t("sites-field-password")).id;
                        ui.add(egui::TextEdit::singleline(&mut prompt.password).password(true))
                            .labelled_by(label);
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if ui.button(i18n.t("action-connect")).clicked() || entered {
                        decision = Some(Some((prompt.user.clone(), prompt.password.clone())));
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        decision = Some(None);
                    }
                });
            });
        if let Some(answer) = decision {
            self.answer_password(answer);
        }
    }

    /// Asks whether to trust a certificate the engine refused.
    fn certificate_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.certificate else {
            return;
        };
        let palette = self.palette();
        let mut decision = None;
        egui::Window::new(self.i18n.t("certificate-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Warning, palette.insecure);
                    ui.label(self.i18n.t_with(
                        "certificate-question",
                        &[("host", prompt.host.clone().into())],
                    ));
                });
                ui.weak(self.i18n.t_with(
                    "certificate-reason",
                    &[("reason", prompt.reason.clone().into())],
                ));
                ui.add_space(6.0);
                ui.label(self.i18n.t("certificate-fingerprint"));
                ui.add(
                    egui::Label::new(RichText::new(prompt.fingerprint.to_string()).monospace())
                        .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("certificate-trust")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });

        if let Some(trust) = decision {
            self.answer_certificate(trust);
        }
    }

    /// Says what this program is: logo, version, who made it, licence.
    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        // The logo is drawn for the background it will stand on.
        let theme = self.theme;
        if self
            .about_logo
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != theme)
        {
            let bytes = match theme {
                Theme::Dark => LOGO_DARK,
                Theme::Light => LOGO,
            };
            self.about_logo = eframe::icon_data::from_png_bytes(bytes).ok().map(|logo| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [logo.width as usize, logo.height as usize],
                    &logo.rgba,
                );
                (
                    theme,
                    ctx.load_texture("about-logo", image, egui::TextureOptions::LINEAR),
                )
            });
        }
        let mut open = true;
        let mut close = false;
        egui::Window::new(self.i18n.t("menu-help-about"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    match &self.about_logo {
                        Some((_, logo)) => {
                            ui.add(
                                egui::Image::new(logo)
                                    .fit_to_exact_size(egui::vec2(350.0, 100.0))
                                    .alt_text(self.i18n.t("app-title")),
                            );
                        }
                        None => {
                            ui.heading(self.i18n.t("app-title"));
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(self.i18n.t("about-description"));
                    ui.add_space(6.0);
                    ui.strong(self.i18n.t_with(
                        "about-version",
                        &[("version", env!("CARGO_PKG_VERSION").into())],
                    ));
                    ui.label(format!("© {COPYRIGHT_YEAR} {AUTHOR}"));
                    ui.add_space(8.0);
                    ui.weak(self.i18n.t("about-licence"));
                    ui.add_space(10.0);
                    close = ui.button(self.i18n.t("action-close")).clicked();
                    ui.add_space(4.0);
                });
            });
        if close || !open {
            self.about_open = false;
        }
    }

    /// Asks whether to reach with the legacy backend a site that has only
    /// encryption the default one refuses.
    fn encryption_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.encryption else {
            return;
        };
        let palette = self.palette();
        let mut decision = None;
        egui::Window::new(self.i18n.t("encryption-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Warning, palette.insecure);
                    ui.label(self.i18n.t_with(
                        "encryption-question",
                        &[("host", prompt.host.clone().into())],
                    ));
                });
                ui.weak(self.i18n.t_with(
                    "certificate-reason",
                    &[("reason", prompt.reason.clone().into())],
                ));
                ui.add_space(6.0);
                ui.label(self.i18n.t("encryption-explanation"));
                ui.add_space(6.0);
                ui.weak(self.i18n.t(if prompt.spec.site_id.is_some() {
                    "encryption-kept"
                } else {
                    "encryption-once"
                }));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("encryption-accept")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });

        if let Some(accept) = decision {
            self.answer_encryption(accept);
        }
    }

    /// Asks whether to trust an SSH host key never seen before; says, and
    /// only says, when a site's key is not the one accepted before.
    fn host_key_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.host_key else {
            return;
        };
        let palette = self.palette();
        let host = [("host", prompt.host.clone().into())];
        let (title, text) = if prompt.changed {
            ("hostkey-changed-title", "hostkey-changed-text")
        } else {
            ("hostkey-title", "hostkey-question")
        };
        let mut decision = None;
        egui::Window::new(self.i18n.t(title))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.horizontal_wrapped(|ui| {
                    icons::show(ui, Icon::Warning, palette.insecure);
                    ui.label(self.i18n.t_with(text, &host));
                });
                ui.add_space(6.0);
                ui.label(self.i18n.t("certificate-fingerprint"));
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} {}", prompt.algorithm, prompt.fingerprint))
                            .monospace(),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    // A changed key is not something to click through.
                    if prompt.changed {
                        if ui.button(self.i18n.t("action-close")).clicked() {
                            decision = Some(false);
                        }
                        return;
                    }
                    if ui.button(self.i18n.t("certificate-trust")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });

        if let Some(trust) = decision {
            self.answer_host_key(trust);
        }
    }

    /// The host key the user is being told about, if any: the key as
    /// `algorithm fingerprint`, and whether it replaces one accepted before.
    #[must_use]
    pub fn pending_host_key(&self) -> Option<(String, bool)> {
        self.host_key.as_ref().map(|prompt| {
            (
                format!("{} {}", prompt.algorithm, prompt.fingerprint),
                prompt.changed,
            )
        })
    }

    /// Answers the host key question: trusting a key never seen before
    /// keeps it with the site and connects again. A key that replaces one
    /// accepted before is never trusted from here, whatever the answer.
    pub fn answer_host_key(&mut self, trust: bool) {
        let Some(mut prompt) = self.host_key.take() else {
            return;
        };
        if !trust || prompt.changed {
            return;
        }
        let key = format!("{} {}", prompt.algorithm, prompt.fingerprint);
        if let Some(site) = prompt
            .spec
            .site_id
            .as_deref()
            .and_then(|id| self.profile.book.site_mut(id))
        {
            site.trusted_host_keys.push(key.clone());
            if let Err(error) = self.profile.save_sites() {
                self.notice = Some(error.to_string());
            }
        }
        if let Some(sftp) = &mut prompt.spec.sftp {
            sftp.host_keys.push(key);
        }
        self.connect_pane(prompt.pane, prompt.spec);
    }

    /// The host whose outdated encryption the user is being asked about, if any.
    #[must_use]
    pub fn pending_encryption(&self) -> Option<&str> {
        self.encryption.as_ref().map(|prompt| prompt.host.as_str())
    }

    /// Answers the question about a site with only outdated encryption:
    /// accepting connects again with the legacy backend, and for a stored
    /// site keeps the choice with it, as the oldest protocol version the
    /// site may use.
    pub fn answer_encryption(&mut self, accept: bool) {
        let Some(mut prompt) = self.encryption.take() else {
            return;
        };
        if !accept || !prompt.spec.allow_legacy_tls() {
            return;
        }
        if let Some(site) = prompt
            .spec
            .site_id
            .as_deref()
            .and_then(|id| self.profile.book.site_mut(id))
        {
            site.options.tls_minimum_version = Some(LegacyTls::widest().oldest);
            if let Err(error) = self.profile.save_sites() {
                self.notice = Some(error.to_string());
            }
        }
        self.connect_pane(prompt.pane, prompt.spec);
    }

    /// The fingerprint of the certificate the user is being asked about, if any.
    #[must_use]
    pub fn pending_certificate(&self) -> Option<Fingerprint> {
        self.certificate.as_ref().map(|prompt| prompt.fingerprint)
    }

    /// Answers the certificate question: trusting it connects again with the
    /// certificate approved for the rest of this run.
    pub fn answer_certificate(&mut self, trust: bool) {
        if let Some(mut prompt) = self.certificate.take()
            && trust
        {
            self.trusted.push(prompt.fingerprint);
            // For a stored site the approval is kept with the site, as
            // FlashFXP keeps the certificate it was shown.
            if let Some(site) = prompt
                .spec
                .site_id
                .as_deref()
                .and_then(|id| self.profile.book.site_mut(id))
            {
                site.trusted_certificates
                    .push(prompt.fingerprint.to_string());
                if let Err(error) = self.profile.save_sites() {
                    self.notice = Some(error.to_string());
                }
            }
            prompt.spec.trust.pinned.push(prompt.fingerprint);
            self.connect_pane(prompt.pane, prompt.spec);
        }
    }

    #[expect(clippy::too_many_lines, reason = "one block per menu")]
    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let t = |key: &str| self.i18n.t(key);
        let mut open_site_manager = false;
        let mut open_preferences = false;
        let mut show_raw_line = false;
        let mut open_import = false;
        let mut open_keys = false;
        let mut open_about = false;
        let mut view_changed = false;
        let mut edit_commands = false;
        let mut run_command = None;
        let mut compare = false;
        let (mut load_queue, mut save_queue) = (false, false);
        let mut open_search = false;
        let mut open_space = false;
        let mut open_schedule = false;
        let mut open_edits = false;
        let mut check_updates = false;
        let mut open_help = false;
        let mut clipboard_monitor = None;
        let mut language = None;
        let mut theme = None;
        let mut queue_command = None;
        let mut clear_queue = false;

        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("menu-session"), |ui| {
                let _ = ui.button(t("menu-session-quick-connect"));
                let _ = ui.button(t("menu-session-new"));
                ui.separator();
                if ui.button(t("menu-session-exit")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(t("menu-sites"), |ui| {
                open_site_manager |= ui.button(t("menu-sites-manager")).clicked();
                open_keys |= ui.button(t("menu-sites-key-manager")).clicked();
                open_import |= ui.button(t("menu-sites-import")).clicked();
            });
            ui.menu_button(t("menu-queue"), |ui| {
                if ui.button(t("menu-queue-transfer")).clicked() {
                    queue_command = Some(Request::Start);
                }
                if ui.button(t("menu-queue-stop")).clicked() {
                    queue_command = Some(Request::StopAfterCurrent);
                }
                ui.separator();
                open_schedule |= ui.button(t("menu-tools-schedule")).clicked();
                ui.separator();
                load_queue |= ui.button(t("menu-queue-load")).clicked();
                save_queue |= ui.button(t("menu-queue-save")).clicked();
                clear_queue |= ui.button(t("menu-queue-clear")).clicked();
            });
            ui.menu_button(t("menu-commands"), |ui| {
                show_raw_line |= ui.button(t("menu-commands-raw")).clicked();
                edit_commands |= ui.button(t("menu-commands-edit")).clicked();
                ui.separator();
                if let Some(index) = commands_menu(ui, &self.profile.commands.commands, &[]) {
                    run_command = Some(index);
                }
            });
            ui.menu_button(t("menu-tools"), |ui| {
                compare |= ui.button(t("menu-tools-compare")).clicked();
                open_search |= ui.button(t("menu-tools-find")).clicked();
                open_space |= ui.button(t("menu-tools-space")).clicked();
                ui.checkbox(
                    &mut self.synchronized_browsing,
                    t("menu-tools-sync-browsing"),
                );
                open_schedule |= ui.button(t("menu-tools-schedule")).clicked();
                open_edits |= ui.button(t("menu-tools-edits")).clicked();
                // FlashFXP "URL Clipboard Monitor", on and off.
                let mut monitor = self.clipboard_on;
                if ui
                    .checkbox(&mut monitor, t("menu-tools-clipboard"))
                    .changed()
                {
                    clipboard_monitor = Some(monitor);
                }
                ui.separator();
                open_preferences |= ui.button(t("menu-tools-preferences")).clicked();
            });
            ui.menu_button(t("menu-view"), |ui| {
                if ui
                    .radio(self.theme == Theme::Dark, t("menu-view-theme-dark"))
                    .clicked()
                {
                    theme = Some(Theme::Dark);
                }
                if ui
                    .radio(self.theme == Theme::Light, t("menu-view-theme-light"))
                    .clicked()
                {
                    theme = Some(Theme::Light);
                }
                ui.separator();
                // FlashFXP "View": the parts of the window that can be put away.
                let interface = &mut self.profile.settings.interface;
                for (shown, key) in [
                    (&mut interface.show_status, "menu-view-status"),
                    (&mut interface.show_queue, "menu-view-queue"),
                    (&mut interface.show_raw_command_line, "menu-view-raw"),
                    (&mut interface.show_graph, "menu-view-graph"),
                    (&mut interface.show_left_tree, "menu-view-left-tree"),
                    (&mut interface.show_right_tree, "menu-view-right-tree"),
                ] {
                    view_changed |= ui.checkbox(shown, t(key)).changed();
                }
                ui.separator();
                ui.menu_button(t("menu-view-language"), |ui| {
                    for candidate in Language::ALL {
                        if ui
                            .radio(self.i18n.language() == candidate, candidate.native_name())
                            .clicked()
                        {
                            language = Some(candidate);
                        }
                    }
                });
            });
            ui.menu_button(t("menu-help"), |ui| {
                open_help |= ui.button(t("menu-help-guide")).clicked();
                // FlashFXP "Help > Check for Updates": where there is a
                // way to check.
                let can_check = self.update_means.is_some();
                check_updates |= ui
                    .add_enabled(can_check, egui::Button::new(t("menu-help-updates")))
                    .clicked();
                open_about |= ui.button(t("menu-help-about")).clicked();
            });
        });
        if open_about {
            self.about_open = true;
        }
        if view_changed && let Err(error) = self.profile.save_settings() {
            self.notice = Some(error.to_string());
        }

        if open_site_manager {
            self.site_manager.open = true;
        }
        if open_preferences {
            self.open_preferences();
        }
        if open_import {
            self.open_import();
        }
        if open_keys {
            self.open_key_manager();
        }
        if edit_commands {
            self.open_commands_editor();
        }
        if compare {
            self.compare_folders();
        }
        if load_queue {
            self.open_load_queue();
        }
        if save_queue {
            self.open_save_queue();
        }
        if open_search {
            self.open_search();
        }
        if open_space {
            self.open_space();
        }
        if open_schedule {
            self.open_schedule();
        }
        if open_edits {
            self.edits_open = true;
        }
        if check_updates {
            self.check_for_updates(true);
        }
        if open_help {
            self.help.open = true;
        }
        if let Some(on) = clipboard_monitor {
            self.set_clipboard_monitor(on);
        }
        if let Some(index) = run_command {
            self.run_command(index);
        }
        if show_raw_line {
            // FlashFXP "View > Raw Command Line": shown from now on.
            self.profile.settings.interface.show_raw_command_line = true;
            if let Err(error) = self.profile.save_settings() {
                self.notice = Some(error.to_string());
            }
        }
        if let Some(language) = language {
            self.i18n.set_language(language);
        }
        if let Some(theme) = theme {
            self.theme = theme;
        }
        if let Some(request) = queue_command {
            self.send(request);
        }
        if clear_queue {
            self.ask_clear_queue();
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let mut connect = false;
        let mut disconnect = false;
        let mut transfer = false;
        let mut queue = false;
        let mut abort = false;

        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let tint = ui.visuals().text_color();
            if icons::button(ui, Icon::Server, &self.i18n.t("sites-title"), tint).clicked() {
                self.site_manager.open = true;
            }
            ui.separator();
            let address = ui.add(
                egui::TextEdit::singleline(&mut self.quick_connect)
                    .hint_text(self.i18n.t("toolbar-quick-connect-hint"))
                    .desired_width(300.0),
            );
            let password = ui.add(
                egui::TextEdit::singleline(&mut self.password)
                    .password(true)
                    .hint_text(self.i18n.t("toolbar-password-hint"))
                    .desired_width(110.0),
            );
            let entered = (address.lost_focus() || password.lost_focus())
                && ui.input(|input| input.key_pressed(egui::Key::Enter));
            connect = icons::button(
                ui,
                Icon::Bolt,
                &self.i18n.t("action-connect"),
                palette.accent,
            )
            .clicked()
                || entered;
            disconnect = ui.button(self.i18n.t("action-disconnect")).clicked();
            ui.separator();
            transfer = icons::button(
                ui,
                Icon::Play,
                &self.i18n.t("action-transfer"),
                palette.done,
            )
            .clicked();
            queue = ui.button(self.i18n.t("action-queue")).clicked();
            abort = icons::button(ui, Icon::Stop, &self.i18n.t("action-abort"), palette.error)
                .clicked();
            ui.separator();

            let mode_label = ui.label(self.i18n.t("transfer-mode")).id;
            let modes = [
                (TransferMode::Auto, "transfer-mode-auto"),
                (TransferMode::Binary, "transfer-mode-binary"),
                (TransferMode::Ascii, "transfer-mode-ascii"),
            ];
            let current = modes
                .iter()
                .find(|(mode, _)| *mode == self.transfer_mode)
                .map_or("", |(_, key)| key);
            let before = self.transfer_mode;
            egui::ComboBox::from_id_salt("transfer_mode")
                .selected_text(self.i18n.t(current))
                .show_ui(ui, |ui| {
                    for (mode, key) in modes {
                        ui.selectable_value(&mut self.transfer_mode, mode, self.i18n.t(key));
                    }
                })
                .response
                .labelled_by(mode_label);
            if self.transfer_mode != before {
                // FlashFXP "Session > Transfer Mode".
                self.send(Request::SetTransferMode(match self.transfer_mode {
                    TransferMode::Auto => lightfxp_config::choices::TransferMode::Auto,
                    TransferMode::Binary => lightfxp_config::choices::TransferMode::Binary,
                    TransferMode::Ascii => lightfxp_config::choices::TransferMode::Ascii,
                }));
            }
        });
        ui.add_space(3.0);

        if connect {
            self.connect();
        }
        if disconnect {
            self.send(Request::Disconnect { pane: self.active });
        }
        if transfer {
            self.transfer_selection();
        }
        if queue {
            self.queue_selection();
        }
        if abort {
            self.abort();
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let palette = self.palette();
        ui.horizontal(|ui| {
            let active = self.queue.iter().find_map(|item| match item.state {
                QueueState::Active {
                    bytes_per_second, ..
                } => Some((item.name.clone(), bytes_per_second)),
                _ => None,
            });
            match (&self.notice, active) {
                (Some(notice), _) => {
                    ui.add(egui::Label::new(RichText::new(notice).color(palette.error)).truncate())
                }
                (None, Some((name, bytes_per_second))) => ui.label(self.i18n.t_with(
                    "status-transferring",
                    &[
                        ("name", name.into()),
                        ("speed", self.display().speed(bytes_per_second).into()),
                    ],
                )),
                (None, None) => ui.weak(self.i18n.t("status-idle")),
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak(
                    self.i18n
                        .t_with("queue-items", &[("count", self.queue.len().into())]),
                );
                // A queue that will start by itself says so where it is always seen.
                if let Some(schedule) = &self.scheduled {
                    let (date, time) = schedule::written(schedule.start);
                    ui.label(self.i18n.t_with(
                        "schedule-in-force",
                        &[("date", date.into()), ("time", time.into())],
                    ));
                }
            });
        });
    }
}

impl eframe::App for App {
    /// Called before every drawing, and by itself while the window is
    /// not being drawn.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.background(ctx);
        self.background_ran = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// What the window about updates says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateNotice {
    /// A check a person asked for is on its way.
    Checking,
    /// This version is newer than the one running.
    Newer(String),
    /// Nothing newer than the one running.
    Latest,
    /// The check could not be made, and why.
    Failed(String),
}

/// The file of an address copied, waited for in a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CopiedFile {
    /// The pane that goes to its folder.
    pane: PaneId,
    /// The folder it is in; empty for the one the site starts in.
    folder: Vec<u8>,
    /// Its name.
    name: Vec<u8>,
    /// Whether the folder is still to be asked for by itself, should the
    /// connection begin somewhere else.
    sought: bool,
}

/// FlashFXP "URL Clipboard Monitor": whether the monitor is on when the
/// preferences are read: off, on, or as it was left.
fn clipboard_at_start(profile: &Profile) -> bool {
    use lightfxp_config::choices::ClipboardMonitor;
    match profile.settings.actions.clipboard_monitor {
        ClipboardMonitor::Off => false,
        ClipboardMonitor::On => true,
        ClipboardMonitor::Previous => profile.remembered.clipboard_monitor.unwrap_or(true),
    }
}

/// The custom commands as nested menus, by the submenu each is under.
/// Returns the position of the one clicked.
fn commands_menu(
    ui: &mut egui::Ui,
    commands: &[lightfxp_config::CustomCommand],
    under: &[String],
) -> Option<usize> {
    let mut clicked = None;
    // Submenus first, in the order their first command appears.
    let mut submenus: Vec<&String> = Vec::new();
    for command in commands {
        if command.menu.len() > under.len()
            && command.menu.starts_with(under)
            && let Some(next) = command.menu.get(under.len())
            && !submenus.contains(&next)
        {
            submenus.push(next);
        }
    }
    for name in submenus {
        let mut deeper = under.to_vec();
        deeper.push(name.clone());
        ui.menu_button(name, |ui| {
            if let Some(index) = commands_menu(ui, commands, &deeper) {
                clicked = Some(index);
            }
        });
    }
    for (index, command) in commands.iter().enumerate() {
        if command.menu == under && ui.button(&command.name).clicked() {
            clicked = Some(index);
            ui.close();
        }
    }
    clicked
}

/// The fields of one custom command in the editor. Returns whether it is
/// to be removed.
fn command_fields(
    ui: &mut egui::Ui,
    command: &mut lightfxp_config::CustomCommand,
    index: usize,
    i18n: &I18n,
) -> bool {
    let mut remove = false;
    egui::Grid::new(("command_editor", index))
        .num_columns(2)
        .spacing([10.0, 5.0])
        .show(ui, |ui| {
            let label = ui.label(i18n.t("prefs-proxy-name")).id;
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut command.name).desired_width(300.0))
                    .labelled_by(label);
                remove = ui.button(i18n.t("action-delete")).clicked();
            });
            ui.end_row();
            let label = ui.label(i18n.t("commands-command")).id;
            ui.add(
                egui::TextEdit::multiline(&mut command.command)
                    .code_editor()
                    .desired_rows(1)
                    .desired_width(520.0),
            )
            .labelled_by(label);
            ui.end_row();
            // The submenu is typed as one line: "glftpd/Statistics".
            let label = ui.label(i18n.t("commands-menu")).id;
            let mut menu = command.menu.join("/");
            if ui
                .add(egui::TextEdit::singleline(&mut menu).desired_width(300.0))
                .labelled_by(label)
                .changed()
            {
                command.menu = menu
                    .split('/')
                    .map(str::trim)
                    .filter(|level| !level.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            ui.end_row();
            let label = ui.label(i18n.t("commands-shortcut")).id;
            ui.add(egui::TextEdit::singleline(&mut command.shortcut).desired_width(160.0))
                .labelled_by(label);
            ui.end_row();
        });
    remove
}
