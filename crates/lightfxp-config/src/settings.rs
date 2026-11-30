// SPDX-License-Identifier: GPL-3.0-or-later

//! Application-wide settings: FlashFXP's Preferences, Filters and File
//! Transfer Rules dialogs.
//!
//! One section per Preferences page. The documentation of each setting gives
//! the FlashFXP label it mirrors; settings FlashFXP does not have say so.

use serde::{Deserialize, Serialize};

use crate::choices::{
    ClipboardMonitor, EditOnSave, FileAction, GraphGrid, GraphMonitor, GraphPosition, GraphScale,
    GraphType, ListStyle, LocalDrop, OnComplete, Orientation, QueueDoubleClick, ReleaseChannel,
    SizeFormat, SortColumn, SpeedFormat, ThemeChoice, TransferMode, VerticalPosition, WebProxy,
};
use crate::rules::{Highlight, SelectiveSet, SkipEntry, SkipWhen, TransferRules};
use crate::site_options::SiteOptions;

/// The version of the settings file layout written by this build.
pub const SCHEMA_VERSION: u32 = 1;

section! {
    /// Preferences > General.
    General {
        /// "Anonymous FTP E-mail Address": sent as the password of anonymous logins.
        anonymous_email: String = "anonymous@example.com".to_owned(),
        /// "Session status window line limit".
        status_line_limit: u32 = 5000,
        /// "Quick Connect sites to keep in history".
        quick_connect_history: u32 = 50,
        /// "Default download folder". Empty for the user's home directory.
        default_download_folder: String = String::new(),
        /// "Use last working folder".
        use_last_working_folder: bool = true,
        /// "Queue: Display restore queue dialog on startup".
        restore_queue_dialog: bool = true,
        /// "Queue: Auto Save queue on change".
        autosave_queue_on_change: bool = true,
        /// "Queue: Auto save queue on exit".
        autosave_queue_on_exit: bool = true,
        /// The interface language, as a code such as `it`. Empty follows the system.
        language: String = String::new(),
        /// Keep the master password in the system's credential store, so the
        /// vault unlocks without asking. LightFXP setting.
        unlock_from_keyring: bool = false,
    }
}

section! {
    /// Preferences > General > Options.
    Behaviour {
        /// "Minimize to system tray".
        minimize_to_tray: bool = false,
        /// "Tab key switches between file lists (v2.x style)".
        tab_switches_lists: bool = true,
        /// "Extended taskbar tray tooltip window".
        extended_tray_tooltip: bool = false,
        /// "Activate FlashFXP window on connect".
        activate_on_connect: bool = false,
        /// "Pop up window for login messages".
        popup_login_messages: bool = false,
        /// "Open Site Manager on Startup".
        open_site_manager_on_startup: bool = false,
        /// "Start with Error/Transfer Status".
        start_with_transfer_status: bool = false,
        /// "Remember last used site in Site Manager".
        remember_last_site: bool = true,
        /// "Enter folder after create".
        enter_folder_after_create: bool = false,
        /// "Interpret ; as raw command delimiter".
        semicolon_separates_raw_commands: bool = false,
        /// "Include Quick Connect sites in history".
        quick_connect_in_history: bool = true,
        /// "Security: Reveal password when selecting password field".
        reveal_password: bool = false,
        /// "Screen reader friendly taskbar caption".
        screen_reader_caption: bool = false,
        /// "Use single color application icon".
        single_colour_icon: bool = false,
    }
}

section! {
    /// Preferences > General > Actions.
    Actions {
        /// "Drag Drop > Drag Drop": between the panes.
        drag_drop: FileAction = FileAction::Transfer,
        /// "Drag Drop > Drag drop from Explorer": from the system's file manager.
        drag_from_system: FileAction = FileAction::Transfer,
        /// "Drag Drop > Local to Local".
        local_to_local: LocalDrop = LocalDrop::Move,
        /// "Mouse Click: Double Click > Local File Listing".
        double_click_local: FileAction = FileAction::Execute,
        /// "Mouse Click: Double Click > Remote File Listing".
        double_click_remote: FileAction = FileAction::Nothing,
        /// "Mouse Click: Double Click > Queue List".
        double_click_queue: QueueDoubleClick = QueueDoubleClick::Nothing,
        /// "Keyboard: Enter Key > Local File Listing".
        enter_local: FileAction = FileAction::Execute,
        /// "Keyboard: Enter Key > Remote File Listing".
        enter_remote: FileAction = FileAction::Nothing,
        /// "Advanced > URL Clipboard Monitor".
        clipboard_monitor: ClipboardMonitor = ClipboardMonitor::On,
        /// "Clipboard > Auto Transfer": start the queue when a copied address is added to it.
        clipboard_auto_transfer: bool = false,
    }
}

section! {
    /// Preferences > General > Confirmations.
    Confirmations {
        /// "Delete files/folders".
        delete: bool = true,
        /// "Moves files/folders".
        move_items: bool = true,
        /// "Clear Queue".
        clear_queue: bool = true,
        /// "Delete queue items".
        delete_queue_items: bool = false,
        /// "Exit with non empty queue".
        exit_with_queue: bool = true,
        /// "Exit during transfer".
        exit_during_transfer: bool = true,
        /// "Saves site changes in Site Manager".
        save_site_changes: bool = true,
        /// "Delete queue in the restore queue".
        delete_saved_queue: bool = true,
    }
}

section! {
    /// Preferences > General > Live Update.
    Updates {
        /// "Auto check for update".
        check_automatically: bool = false,
        /// "every N days", 1 to 30.
        check_every_days: u32 = 7,
        /// "Release type".
        channel: ReleaseChannel = ReleaseChannel::Stable,
        /// "Connections Type": how the update check reaches the web.
        web_proxy: WebProxy = WebProxy::Auto,
        /// "Address" of the web proxy.
        web_proxy_address: String = String::new(),
        /// "Port" of the web proxy.
        web_proxy_port: u16 = 8080,
        /// "User" of the web proxy. Its password lives in the vault under `updates/web-proxy`.
        web_proxy_user: String = String::new(),
    }
}

section! {
    /// Preferences > General > Logging.
    Logging {
        /// "Enable Global logging".
        enabled: bool = false,
        /// "Store logs in unique session folders".
        session_folders: bool = true,
        /// "Number of logs to store on disk (0 = unlimited)".
        keep_logs: u32 = 100,
        /// "Limit session log size (MB)". Zero is unlimited.
        limit_megabytes: u32 = 0,
        /// "Log Folder". Empty for the default location.
        folder: String = String::new(),
        /// "Server: Session": every command sent and reply received.
        session: bool = true,
        /// "Server: Upload".
        uploads: bool = true,
        /// "Server: Download".
        downloads: bool = true,
        /// "Server: Site to Site".
        site_to_site: bool = true,
        /// "File Transfer: Successful".
        successful: bool = true,
        /// "File Transfer: Failed".
        failed: bool = true,
        /// "File Transfer: Skipped".
        skipped: bool = false,
        /// "File Transfer: Summary".
        summary: bool = true,
    }
}

section! {
    /// Preferences > General > Sound Events: a sound file per event, empty for none.
    Sounds {
        /// "Enable Sound Events".
        enabled: bool = false,
        /// "Connect".
        connect: String = String::new(),
        /// "Disconnect".
        disconnect: String = String::new(),
        /// "Connection Lost".
        connection_lost: String = String::new(),
        /// "Queue Complete".
        queue_complete: String = String::new(),
        /// "Error".
        error: String = String::new(),
        /// "File Exists".
        file_exists: String = String::new(),
        /// "Keep Alive Sent".
        keep_alive_sent: String = String::new(),
        /// "Transfer Error".
        transfer_error: String = String::new(),
        /// "Schedule Start".
        schedule_start: String = String::new(),
        /// "Schedule End".
        schedule_end: String = String::new(),
        /// "Server File Search Completed".
        search_completed: String = String::new(),
        /// "Calculate Server Space Used Complete".
        space_calculated: String = String::new(),
        /// "Remote Edit Upload Complete".
        edit_uploaded: String = String::new(),
    }
}

section! {
    /// Preferences > General > View and Edit File.
    ViewEdit {
        /// "Default file viewer". Empty for the system's default program.
        viewer: String = String::new(),
        /// "Default file editor". Empty for the system's default program.
        editor: String = String::new(),
        /// "Remote Edit > Default action on save".
        on_save: EditOnSave = EditOnSave::Prompt,
        /// "Show the active edits window when editing a file".
        show_active_edits: bool = true,
        /// "Remember edit history".
        remember_history: bool = true,
        /// "Create a backup copy of file original file on upload".
        backup_before_upload: bool = false,
        /// `TmpVEPath`: where files are kept while viewed or edited. Empty for the system's temporary folder.
        temporary_folder: String = String::new(),
    }
}

section! {
    /// Preferences > Connection, and Connection > FTP: what is not per-site.
    Connection {
        /// "Network friendly QoS".
        quality_of_service: bool = false,
        /// "Active Mode (PORT): Limit Local Port Range".
        limit_active_ports: bool = false,
        /// "Minimum" of that range.
        active_port_minimum: u16 = 50_000,
        /// "Maximum" of that range.
        active_port_maximum: u16 = 51_000,
        /// "Force active mode to use local IP": an address, a host name, or a
        /// web address that answers with the caller's address. Empty for none.
        active_address: String = String::new(),
        /// "Use this IP only for non-port 21 and SSL/TLS connections".
        active_address_only_when_needed: bool = true,
        /// `file_mem_cache`: megabytes of directory listings kept in memory.
        listing_cache_megabytes: u32 = 2,
    }
}

section! {
    /// Preferences > Connection > Ident.
    Ident {
        /// "Enable Ident".
        enabled: bool = false,
        /// "Enable only when connecting".
        only_while_connecting: bool = true,
        /// "User ID".
        user: String = "lightfxp".to_owned(),
        /// "System".
        system: String = "UNIX".to_owned(),
        /// "Port".
        port: u16 = 113,
    }
}

/// A proxy profile: Preferences > Connection > Proxy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proxy {
    /// "Name".
    pub name: String,
    /// "Type": FlashFXP's numbering, 0 (none) to 15. See the inventory, section 8.
    pub kind: u8,
    /// "Host".
    pub host: String,
    /// "Port".
    pub port: u16,
    /// "User".
    pub user: String,
    /// "Prompt": ask for the password when connecting instead of storing it.
    pub prompt_for_password: bool,
}

section! {
    /// Preferences > Connection > Proxy.
    Proxies {
        /// The profiles. Their passwords live in the vault under `proxy/<name>`.
        profiles: Vec<Proxy> = Vec::new(),
        /// "Make Default": the profile used by sites that name none. Empty for a direct connection.
        default_profile: String = String::new(),
    }
}

section! {
    /// Preferences > Connection > SFTP Encryption: what is offered, in order.
    SftpEncryption {
        /// "Ciphers".
        ciphers: Vec<String> = [
            "aes256-gcm@openssh.com",
            "aes128-gcm@openssh.com",
            "chacha20-poly1305@openssh.com",
            "aes256-ctr",
            "aes192-ctr",
            "aes128-ctr",
        ]
        .map(str::to_owned)
        .to_vec(),
        /// "MACs".
        macs: Vec<String> =
            ["hmac-sha2-512-etm@openssh.com", "hmac-sha2-256-etm@openssh.com", "hmac-sha2-512", "hmac-sha2-256"]
                .map(str::to_owned)
                .to_vec(),
        /// "SFTP: Disable for local network transfers" (compression).
        no_compression_on_local_network: bool = true,
    }
}

section! {
    /// Preferences > Transfer, and Transfer > Options.
    Transfer {
        /// "Transfer Mode (default)".
        mode: TransferMode = TransferMode::Auto,
        /// "Use smart mode handling when auto is selected".
        smart_mode: bool = true,
        /// "On Transfer Complete (default)".
        on_complete: OnComplete = OnComplete::Idle,
        /// "Reset and retry failed transfers".
        retry_failed_before_completing: bool = false,
        /// "Show confirmation" before the completion action.
        confirm_completion_action: bool = true,
        /// "Retry Failed Transfers: Move to the bottom of queue before retrying".
        retry_at_bottom: bool = false,
        /// "Retry Failed Transfers: Upload N Times". Zero does not retry.
        retry_uploads: u32 = 3,
        /// "Retry Failed Transfers: Download N Times".
        retry_downloads: u32 = 3,
        /// "Retry Failed Transfers: Site to Site N Times".
        retry_site_to_site: u32 = 3,
        /// "Check for free space before download".
        check_free_space: bool = true,
        /// "Flash window on transfer complete".
        flash_on_complete: bool = false,
        /// "Advanced: Remove empty folder on upload failure".
        remove_empty_folder_on_failure: bool = false,
        /// "Advanced: Follow symbolic links recursively".
        follow_symbolic_links: bool = false,
        /// "Advanced: Close unused server connections during transfer".
        close_unused_connections: bool = false,
        /// "Advanced: Remove failed transfers from queue".
        remove_failed_from_queue: bool = false,
        /// "Stalled Transfers: Restart transfer if no data is transferred for N seconds". Zero never restarts.
        stalled_seconds: u32 = 60,
        /// "MODE Z: Disable for local network servers".
        no_mode_z_on_local_network: bool = true,
        /// `Zlib_Level`: MODE Z upload compression, 1 to 9.
        mode_z_level: u8 = 6,
        /// "Speed Limits: Disable for local network servers".
        no_speed_limit_on_local_network: bool = false,
        /// `DiskBuffer`: kilobytes buffered before writing a download to disk, 32 to 2048.
        disk_buffer_kilobytes: u32 = 256,
        /// `DirSizeWorker`: compute local folder sizes in the background for the time estimate.
        measure_local_folders: bool = true,
        /// `[run] app`: a program started after each successful transfer. Empty for none.
        run_after_transfer: String = String::new(),
        /// `[run] param`: its arguments; `%f` is the file.
        run_after_transfer_arguments: String = "%f".to_owned(),
        /// "Taskbar Caption: Transfer".
        caption_transfer: String = "LightFXP %s %ttr %p %n".to_owned(),
        /// "Taskbar Caption: FXP Transfer".
        caption_site_to_site: String = "LightFXP %ttr %te %n".to_owned(),
    }
}

section! {
    /// Options > Filters.
    Filters {
        /// "ASCII": extensions (`.html`) or exact names sent in ASCII when the transfer mode is Auto.
        ascii: Vec<String> = [".txt", ".nfo", ".sfv", ".diz", ".htm", ".html", ".css", ".js", ".php", ".pl", ".cgi", ".ini", ".md5"]
            .map(str::to_owned)
            .to_vec(),
        /// "Skip List": the entries.
        skiplist: Vec<SkipEntry> = Vec::new(),
        /// "Enable skip list".
        skiplist_enabled: bool = true,
        /// "Skip 0 byte files".
        skip_empty_files: bool = false,
        /// "Skip empty folders".
        skip_empty_folders: bool = false,
        /// "Display skip items in (colour)". Empty does not mark them.
        skipped_colour: String = "#ff5555".to_owned(),
        /// "When to skip".
        skip_when: SkipWhen = SkipWhen::Both,
        /// "Priority List": masks transferred before everything else, in order.
        priority: Vec<String> = ["*.sfv", "*.nfo"].map(str::to_owned).to_vec(),
        /// "Highlights": the entries, the first match colouring a name.
        highlights: Vec<Highlight> = Vec::new(),
        /// "Highlights: Enabled".
        highlights_enabled: bool = true,
        /// "Selective Transfer": the rule sets.
        selective: Vec<SelectiveSet> = Vec::new(),
    }
}

section! {
    /// Preferences > Interface.
    Interface {
        /// Dark, light, or as the system. LightFXP setting.
        theme: ThemeChoice = ThemeChoice::System,
        /// "Layout: Main".
        panes: Orientation = Orientation::Horizontal,
        /// "Layout: Queue / Status".
        queue_and_status: Orientation = Orientation::Horizontal,
        /// "Layout: Folder Tree".
        folder_tree: Orientation = Orientation::Horizontal,
        /// "Position: Queue / Status".
        queue_position: VerticalPosition = VerticalPosition::Bottom,
        /// "Position: Transfer Graph".
        graph_position: GraphPosition = GraphPosition::Bottom,
        /// "Display: List Icons".
        list_style: ListStyle = ListStyle::Details,
        /// "Display: Break Menu at (lines)". Zero never breaks.
        break_menu_at: u32 = 25,
        /// "Display: Speed format".
        speed_format: SpeedFormat = SpeedFormat::Auto,
        /// "Display: Size Format".
        size_format: SizeFormat = SizeFormat::Auto,
        /// View > Left Folder Tree.
        show_left_tree: bool = false,
        /// View > Right Folder Tree.
        show_right_tree: bool = false,
        /// View > Status Window.
        show_status: bool = true,
        /// View > Queue Window.
        show_queue: bool = true,
        /// View > Raw Command Line.
        show_raw_command_line: bool = false,
        /// View > Graph.
        show_graph: bool = false,
        /// Status window > Timestamp.
        log_timestamps: bool = false,
        /// Status window > Identification Tags: `[L]` and `[R]` before each line.
        log_side_tags: bool = true,
    }
}

section! {
    /// Preferences > Interface > Colors. Each is `#rrggbb`, or empty for the theme's colour.
    Colours {
        /// "File Listing: Text".
        list_text: String = String::new(),
        /// "File Listing: Background".
        list_background: String = String::new(),
        /// "File Listing: Background (offline)".
        list_background_offline: String = String::new(),
        /// "Information Bar: Active".
        bar_active: String = String::new(),
        /// "Information Bar: Normal".
        bar_normal: String = String::new(),
        /// "Status Window: Command".
        log_command: String = String::new(),
        /// "Status Window: Left Server Reply".
        log_reply_left: String = String::new(),
        /// "Status Window: Right Server Reply".
        log_reply_right: String = String::new(),
        /// "Status Window: Error".
        log_error: String = String::new(),
        /// "Status Window: info".
        log_info: String = String::new(),
        /// "Status Window: Queue Completed".
        log_queue_completed: String = String::new(),
        /// "Status Window: URL".
        log_url: String = String::new(),
        /// "Status Window: Background".
        log_background: String = String::new(),
        /// "Transfer Progress bar: Existing Progress".
        progress_existing: String = String::new(),
        /// "Transfer Progress bar: New Progress".
        progress_new: String = String::new(),
        /// "Transfer Progress bar: Blend with window theme".
        progress_blend: bool = true,
    }
}

section! {
    /// Preferences > Interface > File Browser.
    FileBrowser {
        /// "File List Default Sort: Local".
        sort_local: SortColumn = SortColumn::Name,
        /// Its direction: Z-A when set.
        sort_local_descending: bool = false,
        /// "File List Default Sort: Remote".
        sort_remote: SortColumn = SortColumn::Name,
        /// Its direction: Z-A when set.
        sort_remote_descending: bool = false,
        /// "Auto size file list columns".
        autosize_file_columns: bool = false,
        /// "Auto size queue list columns".
        autosize_queue_columns: bool = false,
        /// "Group folders on top".
        folders_first: bool = true,
        /// "Group symbolic link folders under regular folder".
        links_after_folders: bool = true,
        /// "Full row select".
        full_row_select: bool = true,
        /// "Grid lines".
        grid_lines: bool = false,
        /// "Folder Tree: Auto expand folders".
        tree_auto_expand: bool = false,
        /// "Folder Tree: Double click to change folder".
        tree_double_click: bool = false,
        /// "Local Browser: Show Hidden Files, folders, or drives". Hidden items are not transferred either when off.
        show_hidden_local: bool = false,
        /// Site browser: show the hidden files (names that start with a dot) a site lists. A site lists them only if its list parameters ask for them.
        show_hidden_remote: bool = true,
        /// `CDiT`: include folder sizes in the selection total.
        folders_in_selection_size: bool = false,
        /// `app.browser.delete.recycle`: local deletions go to the system's bin.
        delete_to_bin: bool = true,
    }
}

section! {
    /// Preferences > Interface > Fonts. Each is a family name with an optional size, or empty for the default.
    Fonts {
        /// "Application".
        application: String = String::new(),
        /// "File Listing".
        file_list: String = String::new(),
        /// "Status Window".
        status: String = String::new(),
        /// "Queue Window".
        queue: String = String::new(),
        /// "Graph".
        graph: String = String::new(),
    }
}

section! {
    /// Preferences > Interface > Graph.
    Graph {
        /// "Clear graph on connect".
        clear_on_connect: bool = false,
        /// "Monitor".
        monitor: GraphMonitor = GraphMonitor::DuringTransfer,
        /// "Scale Values".
        scale: GraphScale = GraphScale::Left,
        /// "Disable hint window".
        no_hint: bool = false,
        /// "Grid Style".
        grid: GraphGrid = GraphGrid::Dotted,
        /// "Type".
        kind: GraphType = GraphType::Solid,
        /// "Max Value", in kilobits per second. Zero is automatic.
        maximum_kbps: u32 = 0,
        /// "Colors: Transfer". Each colour is `#rrggbb`, or empty for the theme's.
        colour_transfer: String = String::new(),
        /// "Colors: Text".
        colour_text: String = String::new(),
        /// "Colors: Grid".
        colour_grid: String = String::new(),
        /// "Colors: Border".
        colour_border: String = String::new(),
        /// "Colors: Graph background".
        colour_graph_background: String = String::new(),
        /// "Colors: Background".
        colour_background: String = String::new(),
    }
}

structured!(Vec<Proxy>);

/// A section of the settings: its name in the file, and its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The name of the section in the file.
    pub id: &'static str,
    /// Its settings, in the order of the file.
    pub settings: Vec<crate::describe::Described>,
}

/// Everything in the settings file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The layout version of the file this was read from.
    pub schema: u32,
    /// Preferences > General.
    pub general: General,
    /// Preferences > General > Options.
    pub behaviour: Behaviour,
    /// Preferences > General > Actions.
    pub actions: Actions,
    /// Preferences > General > Confirmations.
    pub confirmations: Confirmations,
    /// Preferences > General > Live Update.
    pub updates: Updates,
    /// Preferences > General > Logging.
    pub logging: Logging,
    /// Preferences > General > Sound Events.
    pub sounds: Sounds,
    /// Preferences > General > View and Edit File.
    pub view_edit: ViewEdit,
    /// Preferences > Connection.
    pub connection: Connection,
    /// Preferences > Connection > Ident.
    pub ident: Ident,
    /// Preferences > Connection > Proxy.
    pub proxies: Proxies,
    /// Preferences > Connection > SFTP Encryption.
    pub sftp: SftpEncryption,
    /// Preferences > Transfer.
    pub transfer: Transfer,
    /// Options > Filters.
    pub filters: Filters,
    /// Options > File Transfer Rules.
    pub rules: TransferRules,
    /// Preferences > Interface.
    pub interface: Interface,
    /// Preferences > Interface > Colors.
    pub colours: Colours,
    /// Preferences > Interface > File Browser.
    pub file_browser: FileBrowser,
    /// Preferences > Interface > Fonts.
    pub fonts: Fonts,
    /// Preferences > Interface > Graph.
    pub graph: Graph,
    /// The values every site starts from: the "(Global)" choices of the Site Manager.
    pub site: SiteOptions,
}

impl Settings {
    /// The settings of a fresh installation.
    #[must_use]
    pub fn new() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            ..Self::default()
        }
    }

    /// Every section with its settings described, in the order of FlashFXP's
    /// Preferences: what an interface needs to let each of them be changed.
    #[must_use]
    pub fn sections() -> Vec<Section> {
        let section = |id, settings| Section { id, settings };
        vec![
            section("general", General::described()),
            section("behaviour", Behaviour::described()),
            section("actions", Actions::described()),
            section("confirmations", Confirmations::described()),
            section("updates", Updates::described()),
            section("logging", Logging::described()),
            section("sounds", Sounds::described()),
            section("view_edit", ViewEdit::described()),
            section("connection", Connection::described()),
            section("ident", Ident::described()),
            section("proxies", Proxies::described()),
            section("sftp", SftpEncryption::described()),
            section("transfer", Transfer::described()),
            section("filters", Filters::described()),
            section("rules", TransferRules::described()),
            section("interface", Interface::described()),
            section("colours", Colours::described()),
            section("file_browser", FileBrowser::described()),
            section("fonts", Fonts::described()),
            section("graph", Graph::described()),
            section("site", SiteOptions::described()),
        ]
    }

    /// Every setting's key, as `section.name`, for checking that the options
    /// inventory is covered.
    #[must_use]
    pub fn keys() -> Vec<String> {
        let sections: [(&str, &[&str]); 20] = [
            ("general", General::KEYS),
            ("behaviour", Behaviour::KEYS),
            ("actions", Actions::KEYS),
            ("confirmations", Confirmations::KEYS),
            ("updates", Updates::KEYS),
            ("logging", Logging::KEYS),
            ("sounds", Sounds::KEYS),
            ("view_edit", ViewEdit::KEYS),
            ("connection", Connection::KEYS),
            ("ident", Ident::KEYS),
            ("proxies", Proxies::KEYS),
            ("sftp", SftpEncryption::KEYS),
            ("transfer", Transfer::KEYS),
            ("filters", Filters::KEYS),
            ("interface", Interface::KEYS),
            ("colours", Colours::KEYS),
            ("file_browser", FileBrowser::KEYS),
            ("fonts", Fonts::KEYS),
            ("graph", Graph::KEYS),
            ("site", SiteOptions::KEYS),
        ];
        let mut keys: Vec<String> = sections
            .iter()
            .flat_map(|(section, names)| names.iter().map(move |name| format!("{section}.{name}")))
            .collect();
        // The transfer rules are a struct of their own rather than a macro section.
        keys.extend(
            [
                "rules",
                "no_match",
                "on_error",
                "ask_timeout_seconds",
                "rollback_kb",
                "resume_binary_only",
                "request_size_and_date",
                "preserve_date_upload",
                "preserve_date_download",
                "preserve_date_site_to_site",
            ]
            .map(|name| format!("rules.{name}")),
        );
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_described_where_the_file_has_it() {
        use crate::describe::Kind;
        let sections = Settings::sections();
        // The same keys as the inventory check uses, section by section.
        let described: Vec<String> = sections
            .iter()
            .flat_map(|section| {
                section
                    .settings
                    .iter()
                    .map(move |setting| format!("{}.{}", section.id, setting.key))
            })
            .collect();
        let mut expected = Settings::keys();
        let mut found = described.clone();
        expected.sort();
        found.sort();
        assert_eq!(found, expected);

        // What is described is what a file holds: the same sections, the
        // same names, and a value of the kind announced.
        let file = toml::Value::try_from(Settings::new()).unwrap();
        for section in &sections {
            let table = file
                .get(section.id)
                .and_then(toml::Value::as_table)
                .unwrap_or_else(|| panic!("the file has a [{}] section", section.id));
            assert_eq!(table.len(), section.settings.len(), "[{}]", section.id);
            for setting in &section.settings {
                let value = table
                    .get(setting.key)
                    .unwrap_or_else(|| panic!("{}.{} is in the file", section.id, setting.key));
                let fits = match &setting.kind {
                    Kind::Toggle => value.is_bool(),
                    Kind::Number { .. } => value.is_integer(),
                    Kind::Text => value.is_str(),
                    Kind::List => value
                        .as_array()
                        .is_some_and(|items| items.iter().all(toml::Value::is_str)),
                    Kind::Choice(names) => {
                        assert!(names.len() > 1 && names.iter().all(|name| !name.is_empty()));
                        value
                            .as_str()
                            .is_some_and(|name| names.iter().any(|known| known == name))
                    }
                    Kind::Other => true,
                };
                assert!(
                    fits,
                    "{}.{} = {value} is not a {:?}",
                    section.id, setting.key, setting.kind
                );
                assert!(
                    !setting.label().is_empty(),
                    "{}.{}",
                    section.id,
                    setting.key
                );
            }
        }
    }

    #[test]
    fn a_fresh_file_round_trips() {
        let settings = Settings::new();
        let text = toml::to_string(&settings).unwrap();
        let read: Settings = toml::from_str(&text).unwrap();
        assert_eq!(read, settings);
        assert_eq!(read.schema, SCHEMA_VERSION);
    }

    #[test]
    fn an_empty_file_is_the_defaults() {
        let settings: Settings = toml::from_str("").unwrap();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn changed_values_survive() {
        let mut settings = Settings::new();
        settings.general.anonymous_email = "someone@example.org".to_owned();
        settings.actions.double_click_remote = FileAction::Transfer;
        settings.transfer.retry_site_to_site = 9;
        settings.ident.enabled = true;
        settings.proxies.profiles.push(Proxy {
            name: "office".to_owned(),
            kind: 3,
            host: "proxy.example.org".to_owned(),
            port: 1080,
            user: "me".to_owned(),
            prompt_for_password: false,
        });
        settings.filters.highlights.push(Highlight {
            mask: "*.nfo".to_owned(),
            colour: "#ffcc00".to_owned(),
        });
        settings.site.keep_alive = true;

        let text = toml::to_string(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let settings: Settings = toml::from_str("[transfer]\nretry_uploads = 0\n").unwrap();
        assert_eq!(settings.transfer.retry_uploads, 0);
        assert_eq!(
            settings.transfer.retry_downloads,
            Transfer::default().retry_downloads
        );
        assert_eq!(settings.ident, Ident::default());
    }

    #[test]
    fn a_file_with_an_option_that_no_longer_exists_is_still_read() {
        // These were in the files of earlier versions.
        let old = "[site]\nsimultaneous_transfers = 3\nretry_count = 9\nsftp_version = \"v3\"\n\
                   tls_compression = true\nstrict_character_encoding = true\n\
                   [view_edit]\nhistory_includes_uploads = true\nremember_history = false\n\
                   [connection]\nnat_workaround = true\n";
        let settings: Settings = toml::from_str(old).unwrap();
        assert_eq!(settings.site.retry_count, 9);
        assert!(!settings.view_edit.remember_history);
        assert!(
            !settings.site.needs_legacy_tls(),
            "what asked for compression no longer makes a site a legacy one"
        );
        let written = toml::to_string(&settings).unwrap();
        for gone in [
            "simultaneous_transfers",
            "sftp_version",
            "tls_compression",
            "strict_character_encoding",
            "history_includes_uploads",
            "nat_workaround",
        ] {
            assert!(!written.contains(gone), "{gone} is dropped");
        }
    }

    #[test]
    fn defaults_that_follow_flashfxp() {
        let settings = Settings::new();
        assert_eq!(settings.general.quick_connect_history, 50);
        assert_eq!(settings.actions.drag_drop, FileAction::Transfer);
        assert_eq!(settings.actions.double_click_local, FileAction::Execute);
        assert_eq!(settings.actions.double_click_remote, FileAction::Nothing);
        assert_eq!(settings.actions.clipboard_monitor, ClipboardMonitor::On);
        assert_eq!(settings.ident.port, 113);
        assert_eq!(settings.transfer.mode, TransferMode::Auto);
        assert_eq!(settings.transfer.on_complete, OnComplete::Idle);
        assert_eq!(settings.transfer.stalled_seconds, 60);
        assert_eq!(settings.transfer.disk_buffer_kilobytes, 256);
        assert_eq!(settings.interface.break_menu_at, 25);
        assert_eq!(settings.site.keep_alive_interval_seconds, 120);
        assert_eq!(settings.site.cache_expiry_minutes, 30);
        assert_eq!(settings.site.noop_during_transfer_interval_seconds, 45);
        assert!(settings.general.autosave_queue_on_exit);
    }

    #[test]
    fn keys_are_unique_and_plentiful() {
        let keys = Settings::keys();
        let unique: std::collections::BTreeSet<&String> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len(), "a key is declared twice");
        assert!(keys.len() > 250, "only {} keys", keys.len());
        assert!(keys.contains(&"site.list_command".to_owned()));
        assert!(keys.contains(&"rules.on_error".to_owned()));
    }
}
