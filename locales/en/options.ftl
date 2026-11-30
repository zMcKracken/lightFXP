# The Preferences window: its own texts, the names of its sections, and one
# label for every setting. The labels are the ones FlashFXP uses where it has one.

prefs-title = Preferences
prefs-search = Search options
prefs-nothing-found = No option matches the search.
prefs-apply = Apply
prefs-restore-defaults = Restore defaults
prefs-structured-hint = Edited as text for now. An invalid value is not saved.
prefs-invalid = This value is not valid: { $reason }
prefs-saved = Preferences saved.
prefs-add-line = One per line
prefs-proxy-name = Name
prefs-proxy-add = Add a proxy
prefs-proxy-type = Type
prefs-proxy-ask = Ask for the password when connecting
prefs-proxy-vault-locked = The vault is locked: the proxy passwords typed were not saved.
prefs-proxy-password-hint = leave blank to keep the one stored

## Sections
prefs-section-general = General
prefs-section-behaviour = Options
prefs-section-actions = Actions
prefs-section-confirmations = Confirmations
prefs-section-updates = Live update
prefs-section-logging = Logging
prefs-section-sounds = Sound events
prefs-section-view_edit = View and edit files
prefs-section-connection = Connection
prefs-section-ident = Ident
prefs-section-proxies = Proxy
prefs-section-sftp = SFTP encryption
prefs-section-transfer = Transfer
prefs-section-filters = Filters
prefs-section-rules = File transfer rules
prefs-section-interface = Interface
prefs-section-colours = Colours
prefs-section-file_browser = File browser
prefs-section-fonts = Fonts
prefs-section-graph = Graph
prefs-section-site = Site defaults

## Groups of the per-site options
prefs-group-listing = Listing
prefs-group-data = Data connection
prefs-group-connection = Connection
prefs-group-keep_alive = Keep alive
prefs-group-encryption = Encryption
prefs-group-transfer = Transfer
prefs-group-browsing = Browsing
prefs-group-sftp = SFTP
prefs-group-glftpd = glftpd

## General
opt-general-anonymous_email = Anonymous FTP E-mail Address
opt-general-status_line_limit = Session status window line limit
opt-general-quick_connect_history = Quick Connect sites to keep in history
opt-general-default_download_folder = Default download folder
opt-general-use_last_working_folder = Use last working folder
opt-general-restore_queue_dialog = Queue: Display restore queue dialog on startup
opt-general-autosave_queue_on_change = Queue: Auto Save queue on change
opt-general-autosave_queue_on_exit = Queue: Auto save queue on exit
opt-general-language = Language
opt-general-unlock_from_keyring = Keep the master password in the system's credential store

## Options
opt-behaviour-minimize_to_tray = Minimize to system tray
opt-behaviour-tab_switches_lists = Tab key switches between file lists (v2.x style)
opt-behaviour-extended_tray_tooltip = Extended taskbar tray tooltip window
opt-behaviour-activate_on_connect = Activate the window on connect
opt-behaviour-popup_login_messages = Pop up window for login messages
opt-behaviour-open_site_manager_on_startup = Open Site Manager on Startup
opt-behaviour-start_with_transfer_status = Start with Error/Transfer Status
opt-behaviour-remember_last_site = Remember last used site in Site Manager
opt-behaviour-enter_folder_after_create = Enter folder after create
opt-behaviour-semicolon_separates_raw_commands = Interpret ; as raw command delimiter
opt-behaviour-quick_connect_in_history = Include Quick Connect sites in history
opt-behaviour-reveal_password = Security: Reveal password when selecting password field
opt-behaviour-screen_reader_caption = Screen reader friendly taskbar caption
opt-behaviour-single_colour_icon = Use single color application icon

## Actions
opt-actions-drag_drop = Drag and drop
opt-actions-drag_from_system = Drag and drop from the file manager
opt-actions-local_to_local = Drag and drop: local to local
opt-actions-double_click_local = Double click: local file listing
opt-actions-double_click_remote = Double click: remote file listing
opt-actions-double_click_queue = Double click: queue list
opt-actions-enter_local = Enter key: local file listing
opt-actions-enter_remote = Enter key: remote file listing
opt-actions-clipboard_monitor = URL clipboard monitor
opt-actions-clipboard_auto_transfer = Clipboard: auto transfer

## Confirmations
opt-confirmations-delete = Delete files/folders
opt-confirmations-move_items = Move files/folders
opt-confirmations-clear_queue = Clear Queue
opt-confirmations-delete_queue_items = Delete queue items
opt-confirmations-exit_with_queue = Exit with non empty queue
opt-confirmations-exit_during_transfer = Exit during transfer
opt-confirmations-save_site_changes = Save site changes in Site Manager
opt-confirmations-delete_saved_queue = Delete a queue in the restore queue dialog

## Live update
opt-updates-check_automatically = Auto check for update
opt-updates-check_every_days = Check every N days
opt-updates-channel = Release type
opt-updates-web_proxy = Update check: connection type
opt-updates-web_proxy_address = Update check: proxy address
opt-updates-web_proxy_port = Update check: proxy port
opt-updates-web_proxy_user = Update check: proxy user

## Logging
opt-logging-enabled = Enable global logging
opt-logging-session_folders = Store logs in unique session folders
opt-logging-keep_logs = Number of logs to store on disk (0 = unlimited)
opt-logging-limit_megabytes = Limit session log size (MB)
opt-logging-folder = Log Folder
opt-logging-session = Log: session
opt-logging-uploads = Log: uploads
opt-logging-downloads = Log: downloads
opt-logging-site_to_site = Log: site to site
opt-logging-successful = Log file transfers: successful
opt-logging-failed = Log file transfers: failed
opt-logging-skipped = Log file transfers: skipped
opt-logging-summary = Log file transfers: summary

## Sound events
opt-sounds-enabled = Enable Sound Events
opt-sounds-connect = Sound: connect
opt-sounds-disconnect = Sound: disconnect
opt-sounds-connection_lost = Sound: connection lost
opt-sounds-queue_complete = Sound: queue complete
opt-sounds-error = Sound: error
opt-sounds-file_exists = Sound: file exists
opt-sounds-keep_alive_sent = Sound: keep alive sent
opt-sounds-transfer_error = Sound: transfer error
opt-sounds-schedule_start = Sound: schedule start
opt-sounds-schedule_end = Sound: schedule end
opt-sounds-search_completed = Sound: server file search completed
opt-sounds-space_calculated = Sound: server space calculation complete
opt-sounds-edit_uploaded = Sound: remote edit upload complete

## View and edit files
opt-view_edit-viewer = Default file viewer
opt-view_edit-editor = Default file editor
opt-view_edit-on_save = Remote edit: default action on save
opt-view_edit-show_active_edits = Show the active edits window when editing a file
opt-view_edit-remember_history = Remember edit history
opt-view_edit-history_includes_uploads = Include uploads in the edit history
opt-view_edit-backup_before_upload = Create a backup copy of the original file on upload
opt-view_edit-temporary_folder = Folder for files being viewed or edited

## Connection
opt-connection-quality_of_service = Network friendly QoS
opt-connection-limit_active_ports = Active mode (PORT): limit local port range
opt-connection-active_port_minimum = Active mode: lowest port
opt-connection-active_port_maximum = Active mode: highest port
opt-connection-active_address = Force active mode to use this IP address
opt-connection-active_address_only_when_needed = Use this IP only for non-port 21 and SSL/TLS connections
opt-connection-listing_cache_megabytes = Memory for cached listings (MB)
opt-connection-nat_workaround = Work around routers that rewrite FTP commands

## Ident
opt-ident-enabled = Enable Ident
opt-ident-only_while_connecting = Ident: enable only when connecting
opt-ident-user = Ident: user ID
opt-ident-system = Ident: system
opt-ident-port = Ident: port

## Proxy
opt-proxies-profiles = Proxy servers
opt-proxies-default_profile = Default proxy server

## SFTP encryption
opt-sftp-ciphers = SFTP ciphers, in order
opt-sftp-macs = SFTP MACs, in order
opt-sftp-no_compression_on_local_network = SFTP compression: disable for local network transfers

## Transfer
opt-transfer-mode = Transfer mode (default)
opt-transfer-smart_mode = Use smart mode handling when auto is selected
opt-transfer-on_complete = On transfer complete (default)
opt-transfer-retry_failed_before_completing = On transfer complete: reset and retry failed transfers first
opt-transfer-confirm_completion_action = On transfer complete: show confirmation
opt-transfer-retry_at_bottom = Retry failed transfers: move to the bottom of the queue first
opt-transfer-retry_uploads = Retry failed transfers: uploads, N times
opt-transfer-retry_downloads = Retry failed transfers: downloads, N times
opt-transfer-retry_site_to_site = Retry failed transfers: site to site, N times
opt-transfer-check_free_space = Check for free space before download
opt-transfer-flash_on_complete = Flash window on transfer complete
opt-transfer-remove_empty_folder_on_failure = Remove empty folder on upload failure
opt-transfer-follow_symbolic_links = Follow symbolic links recursively
opt-transfer-close_unused_connections = Close unused server connections during transfer
opt-transfer-remove_failed_from_queue = Remove failed transfers from queue
opt-transfer-stalled_seconds = Restart a transfer if no data is transferred for N seconds
opt-transfer-no_mode_z_on_local_network = MODE Z: disable for local network servers
opt-transfer-mode_z_level = MODE Z: compression level
opt-transfer-no_speed_limit_on_local_network = Speed limits: disable for local network servers
opt-transfer-disk_buffer_kilobytes = Disk buffer (KB)
opt-transfer-measure_local_folders = Measure the size of local folders in the background
opt-transfer-run_after_transfer = Program to run after each transfer
opt-transfer-run_after_transfer_arguments = Arguments for the program run after each transfer
opt-transfer-caption_transfer = Window title during a transfer
opt-transfer-caption_site_to_site = Window title during a site-to-site transfer

## Filters
opt-filters-ascii = Files transferred as text (ASCII)
opt-filters-skiplist = Skip list
opt-filters-skiplist_enabled = Enable skip list
opt-filters-skip_empty_files = Skip 0 byte files
opt-filters-skip_empty_folders = Skip empty folders
opt-filters-skipped_colour = Colour of skipped items
opt-filters-skip_when = When to skip
opt-filters-priority = Priority list
opt-filters-highlights = Highlights
opt-filters-highlights_enabled = Enable highlights
opt-filters-selective = Selective transfer sets

## File transfer rules
opt-rules-rules = File transfer rules
opt-rules-no_match = If no rules match then
opt-rules-on_error = On transfer error
opt-rules-ask_timeout_seconds = When asked, wait N seconds, then overwrite (0 = wait)
opt-rules-rollback_kb = KB to roll back on resumed downloads
opt-rules-resume_binary_only = Only resume files transferred in binary mode
opt-rules-request_size_and_date = Request size/date prior to transfer
opt-rules-preserve_date_upload = Preserve file date: upload
opt-rules-preserve_date_download = Preserve file date: download
opt-rules-preserve_date_site_to_site = Preserve file date: site to site

## Interface
opt-interface-theme = Theme
opt-interface-panes = Layout: main panes
opt-interface-queue_and_status = Layout: queue and status
opt-interface-folder_tree = Layout: folder tree
opt-interface-queue_position = Position: queue and status
opt-interface-graph_position = Position: transfer graph
opt-interface-list_style = File list icons
opt-interface-break_menu_at = Break menus at (lines)
opt-interface-speed_format = Speed format
opt-interface-size_format = Size format
opt-interface-show_left_tree = Show the left folder tree
opt-interface-show_right_tree = Show the right folder tree
opt-interface-show_status = Show the status window
opt-interface-show_queue = Show the queue window
opt-interface-show_raw_command_line = Show the raw command line
opt-interface-show_graph = Show the graph
opt-interface-log_timestamps = Status window: timestamps
opt-interface-log_side_tags = Status window: identification tags

## Colours
opt-colours-list_text = File listing: text
opt-colours-list_background = File listing: background
opt-colours-list_background_offline = File listing: background (offline)
opt-colours-bar_active = Information bar: active
opt-colours-bar_normal = Information bar: normal
opt-colours-log_command = Status window: command
opt-colours-log_reply_left = Status window: left server reply
opt-colours-log_reply_right = Status window: right server reply
opt-colours-log_error = Status window: error
opt-colours-log_info = Status window: information
opt-colours-log_queue_completed = Status window: queue completed
opt-colours-log_url = Status window: URL
opt-colours-log_background = Status window: background
opt-colours-progress_existing = Progress bar: existing progress
opt-colours-progress_new = Progress bar: new progress
opt-colours-progress_blend = Progress bar: blend with the theme

## File browser
opt-file_browser-sort_local = Default sort: local
opt-file_browser-sort_local_descending = Default sort: local, descending
opt-file_browser-sort_remote = Default sort: remote
opt-file_browser-sort_remote_descending = Default sort: remote, descending
opt-file_browser-autosize_file_columns = Auto size file list columns
opt-file_browser-autosize_queue_columns = Auto size queue list columns
opt-file_browser-folders_first = Group folders on top
opt-file_browser-links_after_folders = Group symbolic link folders under regular folders
opt-file_browser-full_row_select = Full row select
opt-file_browser-grid_lines = Grid lines
opt-file_browser-tree_auto_expand = Folder tree: auto expand folders
opt-file_browser-tree_double_click = Folder tree: double click to change folder
opt-file_browser-show_hidden_local = Local browser: show hidden files, folders and drives
opt-file_browser-show_hidden_remote = Site browser: show hidden files (names that start with a dot)
opt-file_browser-folders_in_selection_size = Count folders in the size of the selection
opt-file_browser-delete_to_bin = Delete local files to the recycle bin

## Fonts
opt-fonts-application = Font: application
opt-fonts-file_list = Font: file listing
opt-fonts-status = Font: status window
opt-fonts-queue = Font: queue window
opt-fonts-graph = Font: graph

## Graph
opt-graph-clear_on_connect = Clear graph on connect
opt-graph-monitor = Graph: monitor
opt-graph-scale = Graph: scale values
opt-graph-no_hint = Graph: disable hint window
opt-graph-grid = Graph: grid style
opt-graph-kind = Graph: type
opt-graph-maximum_kbps = Graph: maximum value (KB/s)
opt-graph-colour_transfer = Graph colour: transfer
opt-graph-colour_text = Graph colour: text
opt-graph-colour_grid = Graph colour: grid
opt-graph-colour_border = Graph colour: border
opt-graph-colour_graph_background = Graph colour: graph background
opt-graph-colour_background = Graph colour: background

## Site defaults
opt-site-list_command = List command
opt-site-list_parameters = List parameters
opt-site-cache_directories = Cache directories
opt-site-cache_refresh_on_transfer = Folder cache: refresh on file transfer
opt-site-cache_expiry_minutes = Folder cache: expire after N minutes (0 = never)
opt-site-character_encoding = Character encoding
opt-site-strict_character_encoding = Strict character encoding
opt-site-use_feat = Ask the site what it supports (FEAT)
opt-site-data_mode = Data connection mode
opt-site-passive_address = Address used for passive mode connections
opt-site-use_active_address = Force custom IP address in active mode
opt-site-resume_support = Resume support
opt-site-resume_uploads_with_appe = Use APPE to resume uploads
opt-site-pret = Send PRET before transfers
opt-site-mode_z_list = Compression (MODE Z): List
opt-site-mode_z_upload = Compression (MODE Z): Upload
opt-site-mode_z_download = Compression (MODE Z): Download
opt-site-mode_z_site_to_site = Compression (MODE Z): site to site
opt-site-connect_timeout_seconds = Connect timeout (seconds)
opt-site-retry_delay_seconds = Retry delay (seconds)
opt-site-retry_count = Retry count
opt-site-bind_address = Bind socket to IP
opt-site-ident_user = Ident user ID
opt-site-send_buffer = TCP/IP buffer size: send
opt-site-receive_buffer = TCP/IP buffer size: receive
opt-site-keep_alive = Send anti-idle keep alive
opt-site-keep_alive_command = Keep alive: command
opt-site-keep_alive_interval_seconds = Keep alive: interval (seconds)
opt-site-keep_alive_stop_after_minutes = Keep alive: stop after N minutes (0 = never)
opt-site-noop_during_transfer = Send NOOP command during transfer (not recommended)
opt-site-noop_during_transfer_interval_seconds = NOOP during transfer: interval (seconds)
opt-site-secure_listing = Secure file listing
opt-site-secure_transfers = Secure file transfers
opt-site-secure_site_to_site = Secure site to site transfers
opt-site-allow_clear_site_to_site = Allow unencrypted site to site transfers when encryption is not possible
opt-site-check_data_certificate = Check the certificate of data connections
opt-site-clear_command_channel = After login use Clear Command Channel (CCC)
opt-site-tls_compression = TLS: use compression (legacy)
opt-site-tls_ciphers = TLS: ciphers (legacy)
opt-site-tls_minimum_version = TLS: oldest protocol version
opt-site-download_limit_kbps = Speed limit: download (KB/s, 0 = none)
opt-site-upload_limit_kbps = Speed limit: upload (KB/s, 0 = none)
opt-site-case_conversion_upload = File name case conversion: upload
opt-site-case_conversion_download = File name case conversion: download
opt-site-case_conversion_site_to_site = File name case conversion: site to site
opt-site-site_to_site_method = Site to site method
opt-site-source_uses_active_mode = Site to site: as source use active mode (PORT)
opt-site-target_uses_passive_mode = Site to site: as target use passive mode (PASV)
opt-site-simultaneous_transfers = Transfers at once over separate connections
opt-site-use_skiplist = Use skip list
opt-site-skiplist = Custom skip list
opt-site-transfer_rules = Custom file transfer rules
opt-site-synchronized_browsing = Activate synchronized browsing on connect
opt-site-http_url = Copy URL mapping: HTTP URL
opt-site-http_root_path = Copy URL mapping: server web root path
opt-site-sftp_version = SFTP: protocol version
opt-site-sftp_compression = SFTP: enable compression
opt-site-sftp_ciphers = SFTP: custom ciphers, in order
opt-site-sftp_macs = SFTP: custom MACs, in order
opt-site-sftp_server = SFTP: custom server program
opt-site-kill_ghost_logins = On "too many connections", log in again to drop stale ones

## The alternatives of settings that are a choice
choice-active = Active (PORT)
choice-always = Always
choice-announced = As the server says
choice-ansi = ANSI
choice-ascii = Text (ASCII)
choice-ask = Ask
choice-attributes = Attributes
choice-auto = Auto
choice-automatic = Automatic transfers
choice-beta = Beta
choice-binary = Binary
choice-both = Both
choice-bottom = Bottom
choice-bytes = Bytes
choice-continuously = Continuously
choice-copy = Copy
choice-custom = Custom
choice-cwd = CWD
choice-dark = Dark
choice-date = Date
choice-details = Details
choice-direct = Direct (FXP)
choice-disconnect = Disconnect
choice-dotted = Dotted
choice-during-transfer = During transfers
choice-edit = Edit
choice-execute = Open
choice-extension = Extension
choice-first-upper = First letter upper case
choice-group = Group
choice-hibernate = Hibernate
choice-horizontal = Horizontal
choice-idle = Do nothing
choice-indirect = Indirect (through this computer)
choice-kilobits-per-second = kbit/s
choice-kilobytes = Kilobytes
choice-kilobytes-per-second = KB/s
choice-large-icons = Large icons
choice-left = Left
choice-light = Light
choice-line = Line
choice-list = LIST
choice-log-off = Log off
choice-lower = Lower case
choice-manual = Manual transfers
choice-mlsd = MLSD
choice-move = Move
choice-name = Name
choice-never = Never
choice-no = No
choice-none = None
choice-noop = NOOP
choice-nothing = Nothing
choice-off = Off
choice-on = On
choice-open-both = Open both
choice-open-source = Open the source
choice-open-target = Open the target
choice-overwrite = Overwrite
choice-owner = Owner
choice-passive = Passive (PASV)
choice-previous = As last time
choice-prompt = Ask
choice-pwd = PWD
choice-queue = Queue
choice-quit = Exit the application
choice-refresh = Refresh the listing
choice-rename = Rename
choice-resume = Resume
choice-right = Right
choice-shut-down = Shut down
choice-site-address = The site's own address
choice-size = Size
choice-skip = Skip
choice-sleep = Sleep
choice-small-icons = Small icons
choice-solid = Solid
choice-stable = Stable
choice-stat-l = STAT -l
choice-system = As the system
choice-three-d = 3D
choice-tls10 = TLS 1.0
choice-tls11 = TLS 1.1
choice-tls12 = TLS 1.2
choice-tls13 = TLS 1.3
choice-top = Top
choice-transfer = Transfer
choice-under-queue = Under the queue
choice-under-status = Under the status window
choice-upload = Upload
choice-upper = Upper case
choice-use-rules = Use the rules
choice-utf8 = UTF-8
choice-v2 = 2
choice-v3 = 3
choice-v4 = 4
choice-v5 = 5
choice-v6 = 6
choice-vertical = Vertical
choice-view = View
choice-while-connected = While connected
choice-yes = Yes

# Where an alternative means something else for one setting than its name does elsewhere.
choice-updates-web_proxy-direct = Direct connection
choice-interface-list_style-list = List
choice-graph-kind-solid = Filled

# The editors of rules, skip list and highlights.
choice-any = Any
choice-smaller = Smaller
choice-equal = Equal
choice-larger = Larger
choice-different = Different
choice-older = Older
choice-newer = Newer
choice-download = Download
choice-site-to-site = Site to site
choice-file-name = Name of file
choice-folder-name = Name of folder
choice-file-path = Path of file
choice-folder-path = Path of folder
prefs-rules-size = Size at the destination
prefs-rules-date = Date at the destination
prefs-rules-transfer = Transfer
prefs-rules-action = Action
prefs-rules-add = Add a rule
prefs-skip-pattern = Mask
prefs-skip-compare = Compare with
prefs-skip-add = Add an entry
prefs-highlight-colour = Colour
prefs-highlight-add = Add a highlight
prefs-up = Move up
prefs-down = Move down
