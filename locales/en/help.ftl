# The guide under Help: general topics, then one explanation for every option
# of the preferences and of the sites.

menu-help-guide = Guide
help-title = LightFXP Guide
help-search = Search the guide
help-nothing-found = Nothing in the guide matches the search.
help-topics = Topics
help-options = Options, section by section
help-site-options-note = These are the values every site starts from. In the Site Manager each of them can be changed for one site alone; a site that leaves an option at "Global" follows what is set here.

## General topics

help-topic-start = Getting started
help-topic-start-p1 = The window has two panes side by side. Each pane shows either the files of this computer or the files of a site. Under them are the queue, with what waits to be transferred, and the status window, with the dialogue between the program and the sites.
help-topic-start-p2 = To connect, type an address in the bar at the top (for example ftp://host, ftpes://host for FTP with encryption, ftps://host for implicit TLS, sftp://host) and press Connect. Sites you use often are kept in the Site Manager, with their password in an encrypted vault. Every pane also has a Connect button with the stored sites, so either pane can show a site.
help-topic-start-p3 = Double click a folder to enter it; the ".." row at the top leads back to the folder above. The path of the pane can also be typed. The right mouse button on a file opens the menu with everything that can be done with it. A click on the heading of a column sorts the list by that column; another click turns the order round.

help-topic-transfers = Transferring files
help-topic-transfers-p1 = Select files or folders in one pane and choose Transfer: they go to the folder shown in the other pane. Between this computer and a site that is an upload or a download; between two sites it is a site to site transfer. Queue adds them to the queue without starting.
help-topic-transfers-p2 = A row can also be dragged from one pane to the other, and files can be dropped on the window from the file manager of the system. What a drop or a double click does is chosen under Actions.
help-topic-transfers-p3 = When a file is already there, the file transfer rules decide: overwrite, resume, skip or ask, depending on the sizes and dates of the two files. A transfer that fails is tried again as many times as the preferences say.

help-topic-fxp = Site to site transfers (FXP)
help-topic-fxp-p1 = With a site in each pane, files travel directly from one server to the other without passing through this computer. One server listens and the other connects to it; the program tries the arrangement the site options ask for and, if it is refused, the opposite one.
help-topic-fxp-p2 = The data between the two servers can be encrypted when at least one of them can act as the TLS client (SSCN or CPSV, as glftpd, ProFTPD and DrFTPD can). When neither can, the transfer is refused unless the site allows it to go unencrypted.
help-topic-fxp-p3 = The "Indirect" method passes the data through this computer instead: slower, but it works between any two sites, also SFTP ones.

help-topic-queue = The queue
help-topic-queue-p1 = The queue is worked through from the top, one item at a time. Items can be moved, removed, retried or marked as failed from their menu. The queue can be saved under a name and loaded again, and it is kept from one run to the next if the preferences say so.
help-topic-queue-p2 = Queue > Schedule sets a day and time for the queue to start by itself, and what to do when it has finished. When a transfer completes the program can also disconnect, exit, or put the computer to sleep or turn it off.

help-topic-tools = Tools
help-topic-tools-p1 = Compare folders selects in each pane what the other does not have. Synchronized browsing makes both panes enter and leave folders together. Find files on server looks for names, sizes and dates under a folder of a site, and Space used on server adds up what a folder holds.
help-topic-tools-p2 = View and Edit open a file of a site with a program of this computer; a file that was edited is sent back when it is saved. The Commands menu holds commands of your own to send to a site, and the raw command line under the status window sends anything typed.

help-topic-security = Passwords and encryption
help-topic-security-p1 = Passwords, private keys and proxy passwords are stored in a vault encrypted with a master password; nothing secret is written in the settings files. The master password can be kept in the system's credential store so that it is not asked at every start.
help-topic-security-p2 = A certificate or an SSH host key that is not known is shown with its fingerprint and must be approved once; it is then remembered with the site. A host key that changes is never accepted silently.
help-topic-security-p3 = Sites that only offer old encryption (TLS 1.0 and 1.1, or old ciphers) are reached only after you agree, and the choice is kept with the site.

help-topic-settings = Preferences and site options
help-topic-settings-p1 = Tools > Preferences holds what applies to the whole program. Every option can be found with the search box at the top of that window, and each section can be put back to its original values.
help-topic-settings-p2 = What concerns the connection to a server is set per site in the Site Manager. The section "Site defaults" of the preferences gives the values a site uses when it leaves an option at "Global".
help-topic-settings-p3 = The rest of this guide explains every option, in the order of the preferences.

## Sections

help-section-general = Basic choices: who you are for anonymous sites, where downloads go, the language, and whether the queue is kept between runs.
help-section-behaviour = How the window behaves: what it does at startup and on connecting, the tray icon, and small habits of the keyboard.
help-section-actions = What a double click, the Enter key and a drag do in each list, and what happens when the address of a file is copied elsewhere on the computer.
help-section-confirmations = Which actions ask for confirmation before they are carried out.
help-section-updates = Whether and how often the program looks for a newer version. It only tells you: it never downloads or replaces anything by itself.
help-section-logging = What is written to log files on disk, where, and how much is kept.
help-section-sounds = A sound file (WAV) for each thing that can happen while you are not looking at the window.
help-section-view_edit = Which programs open the files of a site for viewing and editing, and what happens when an edited file is saved.
help-section-connection = Network settings that apply to every connection, mostly for active mode (PORT), where the server connects back to this computer.
help-section-ident = The small Ident service some servers query when you connect, to learn a user name.
help-section-proxies = Proxy servers that connections can go through, and the one used when a site does not choose.
help-section-sftp = The encryption algorithms offered to SFTP servers.
help-section-transfer = How transfers are carried out: text or binary, retries, what to do when everything is done, compression and speed.
help-section-filters = Which files are left out, which go first, which are sent as text and which are shown in colour.
help-section-rules = What to do when a file to transfer is already at its destination, and how resumed transfers and file dates are handled.
help-section-interface = How the window is laid out and which of its parts are shown.
help-section-colours = Colours of the lists, the status window and the progress bar. An empty value leaves the colour of the theme.
help-section-file_browser = How the file lists are sorted and drawn, and how local deletions are done.
help-section-fonts = The size of the text in each part of the window. Only the size given is used; the typeface is that of the program.
help-section-graph = The graph of the transfer speed over the last minutes: when it is updated and how it is drawn.
help-section-site = What governs the connection to a server: listing, data connections, keep alive, encryption, transfer details.

## General

help-general-anonymous_email = The e-mail address sent as the password when logging in to a site anonymously. Servers only ask for it by custom; any address will do.
help-general-status_line_limit = How many lines the status window keeps. Older lines are dropped when the limit is reached.
help-general-quick_connect_history = How many addresses typed in the connection bar are remembered. Zero keeps none.
help-general-default_download_folder = The folder of this computer shown when the program starts. Empty uses your home folder.
help-general-use_last_working_folder = Start in the folder of this computer that was shown when the program was last closed, instead of the default download folder.
help-general-restore_queue_dialog = When the last run left items in the queue, ask at startup whether to put them back, instead of restoring them without asking.
help-general-autosave_queue_on_change = Save the queue to disk every time it changes, so that nothing is lost if the program or the computer stops unexpectedly.
help-general-autosave_queue_on_exit = Save the queue when the program is closed. With this and the previous option both off, the queue is not kept from one run to the next.
help-general-language = The language of the program. It changes at once, without restarting.
help-general-unlock_from_keyring = Keep the master password of the vault in the credential store of the system (the keyring on Linux, Keychain on macOS, Credential Manager on Windows), so that the vault opens by itself when you are logged in.

## Options

help-behaviour-minimize_to_tray = When the window is minimised it leaves the taskbar for an icon in the system tray; a click on the icon brings it back. Under Wayland a program cannot hide its own window: there the icon stays visible while this is on, and a click brings the window to the front. Without a tray on the desktop nothing happens.
help-behaviour-tab_switches_lists = The Tab key moves between the two file lists, as in old versions of FlashFXP, instead of moving through every control of the window.
help-behaviour-extended_tray_tooltip = The tray icon also says what is being transferred, at what speed, and how many items wait in the queue.
help-behaviour-activate_on_connect = Bring the window to the front when a connection to a site succeeds.
help-behaviour-popup_login_messages = Show what a site says at login (its welcome message) in a window of its own.
help-behaviour-open_site_manager_on_startup = Open the Site Manager as soon as the program starts.
help-behaviour-start_with_transfer_status = Start with the status window on the view that shows only transfers and errors, rather than the whole dialogue with the sites.
help-behaviour-remember_last_site = When the Site Manager opens, select the site that was connected to last.
help-behaviour-enter_folder_after_create = After making a new folder, enter it.
help-behaviour-semicolon_separates_raw_commands = In the raw command line, a semicolon separates several commands sent one after the other. Turn it off to send commands that contain a semicolon.
help-behaviour-quick_connect_in_history = Remember the addresses typed in the connection bar, so that they can be chosen again.
help-behaviour-reveal_password = Show the password of a site in clear while its field is selected in the Site Manager. Otherwise it stays hidden.
help-behaviour-screen_reader_caption = Put the name of the site before the name of the program in the title of the window, which is what screen readers announce first.
help-behaviour-single_colour_icon = Keep the icon of the window always the same. When off, the icon carries a dot that says what the program is doing: red offline, orange connecting, blue connected, green transferring. Not every system shows it.

## Actions

help-actions-drag_drop = What happens when files are dragged from one pane to the other: transfer them at once, add them to the queue, or nothing.
help-actions-drag_from_system = What happens to files dropped on the window from the file manager of the system: transfer them to the pane they land on, queue them, or nothing.
help-actions-local_to_local = What a drag does when both panes show folders of this computer: move the files or copy them.
help-actions-double_click_local = What a double click on a file of this computer does: open it, transfer it, queue it, view or edit it. A folder is always entered.
help-actions-double_click_remote = What a double click on a file of a site does: transfer it, queue it, view or edit it, or nothing. A folder is always entered.
help-actions-double_click_queue = What a double click on an item of the queue does, such as showing its source or destination folder in the panes.
help-actions-enter_local = What the Enter key does with the file selected in a list of this computer.
help-actions-enter_remote = What the Enter key does with the file selected in a list of a site.
help-actions-clipboard_monitor = Watch the clipboard for addresses of files on a site (ftp://, ftpes://, ftps://, sftp://). When one is copied anywhere on the computer, the program connects, goes to the folder and queues the file. On, off, or as it was left with the switch in the Tools menu. The clipboard is read only while this is on.
help-actions-clipboard_auto_transfer = Start the transfer of a copied address at once, instead of only adding it to the queue.

## Confirmations

help-confirmations-delete = Ask before deleting files or folders.
help-confirmations-move_items = Ask before moving files or folders by dragging them.
help-confirmations-clear_queue = Ask before emptying the queue.
help-confirmations-delete_queue_items = Ask before removing items from the queue.
help-confirmations-exit_with_queue = Ask before closing the program while items wait in the queue.
help-confirmations-exit_during_transfer = Ask before closing the program while a transfer is running.
help-confirmations-save_site_changes = In the Site Manager, ask whether to save a site that was changed before leaving it. When off, changes are saved without asking.
help-confirmations-delete_saved_queue = Ask before deleting a saved queue from the list of queues.

## Live update

help-updates-check_automatically = Look for a newer version by itself. A window appears only when there is one; Help > Check for Updates asks at any time.
help-updates-check_every_days = How many days pass between one automatic check and the next, from 1 to 30.
help-updates-channel = Which versions count: stable ones only, or beta versions as well.
help-updates-web_proxy = How the check reaches the web: directly, as the system is set up (the usual proxy variables), or through the proxy given below.
help-updates-web_proxy_address = The host name or address of the web proxy used for the check.
help-updates-web_proxy_port = The port of that web proxy.
help-updates-web_proxy_user = The user name for that web proxy, if it asks for one.

## Logging

help-logging-enabled = Write log files to disk. Nothing below has any effect while this is off.
help-logging-session_folders = Give every run of the program a folder of its own for its logs, instead of adding to the same files.
help-logging-keep_logs = How many logs are kept on disk; the oldest are deleted beyond that. Zero keeps them all.
help-logging-limit_megabytes = The largest size a session log may reach, in megabytes. Zero sets no limit.
help-logging-folder = Where the logs are written. Empty uses the logs folder next to the settings.
help-logging-session = Log the dialogue with the sites: commands sent and replies received. Passwords are never written.
help-logging-uploads = Keep a log of uploads.
help-logging-downloads = Keep a log of downloads.
help-logging-site_to_site = Keep a log of site to site transfers.
help-logging-successful = In the transfer logs, write the files that were transferred.
help-logging-failed = In the transfer logs, write the files that failed, with the reason.
help-logging-skipped = In the transfer logs, write the files that were skipped, with the reason.
help-logging-summary = At the end of each queue, write a line with how many files were transferred, failed and skipped.

## Sound events

help-sounds-enabled = Play the sounds chosen below. With this off the program is silent whatever files are set.
help-sounds-connect = The WAV file played when a pane connects to a site. Empty for no sound.
help-sounds-disconnect = The WAV file played when a pane disconnects from a site because you asked.
help-sounds-connection_lost = The WAV file played when a connection is found to be gone.
help-sounds-queue_complete = The WAV file played when the queue comes to its end.
help-sounds-error = The WAV file played when something cannot be done.
help-sounds-file_exists = The WAV file played when a file to transfer is already there and you are asked what to do.
help-sounds-keep_alive_sent = The WAV file played each time a keep alive is sent to a site.
help-sounds-transfer_error = The WAV file played when an item of the queue fails.
help-sounds-schedule_start = The WAV file played when a scheduled queue starts.
help-sounds-schedule_end = The WAV file played when a scheduled queue is stopped because its time is up.
help-sounds-search_completed = The WAV file played when a search of a server finishes.
help-sounds-space_calculated = The WAV file played when the space used on a server has been added up.
help-sounds-edit_uploaded = The WAV file played when a file edited here has been sent back to its site.

## View and edit files

help-view_edit-viewer = The program that opens a file for viewing. Empty uses the program the system associates with the file; "internal" uses the built-in text window; anything else is a program to run, where %f stands for the file.
help-view_edit-editor = The program that opens a file for editing, chosen in the same way as the viewer.
help-view_edit-on_save = What happens when a file of a site being edited is saved by its editor: upload it at once, ask first, or only mark it as changed.
help-view_edit-show_active_edits = Open the list of files being edited whenever a file is opened for editing.
help-view_edit-remember_history = Remember the files of sites that were edited lately, so that they can be opened again from the list.
help-view_edit-backup_before_upload = The first time an edited file is sent back, keep a copy of the original on the site under another name.
help-view_edit-temporary_folder = Where the files of sites are kept while they are viewed or edited. Empty uses the temporary folder of the system. The copies are removed when the program closes.

## Connection

help-connection-quality_of_service = Mark the packets of every connection as bulk data, so that routers that care can let interactive traffic (calls, games) go first.
help-connection-limit_active_ports = In active mode, listen only on ports of the range given below. Needed when a firewall or a router forwards only some ports to this computer.
help-connection-active_port_minimum = The lowest port used for active mode when the range is limited.
help-connection-active_port_maximum = The highest port used for active mode when the range is limited.
help-connection-active_address = The address told to servers in active mode, instead of the one of this computer. Usually the public address of your router, when this computer is behind one.
help-connection-active_address_only_when_needed = Use that address only for connections a router cannot fix by itself: encrypted ones and those to a port other than 21. Plain connections to port 21 are usually rewritten by the router.
help-connection-listing_cache_megabytes = How much memory the listings of folders already visited may take. When it is full, the oldest are forgotten.

## Ident

help-ident-enabled = Answer Ident queries on this computer. Some servers ask it who is connecting, and wait or refuse when there is no answer.
help-ident-only_while_connecting = Answer only while a connection is being made, and stay closed the rest of the time.
help-ident-user = The user name given in the answer.
help-ident-system = The name of the operating system given in the answer, usually UNIX.
help-ident-port = The port the service listens on. The standard one is 113, which on many systems only an administrator may open.

## Proxy

help-proxies-profiles = The proxy servers connections can go through: SOCKS 4, 4a and 5, HTTP CONNECT and the FTP proxy types of FlashFXP. Their passwords are kept in the vault.
help-proxies-default_profile = The proxy used by addresses typed in the connection bar and by sites that leave the choice to the preferences. None connects directly.

## SFTP encryption

help-sftp-ciphers = The ciphers offered to SFTP servers, in order of preference. Names the program does not know are ignored; an empty list uses the defaults.
help-sftp-macs = The integrity algorithms (MACs) offered to SFTP servers, in order of preference.
help-sftp-no_compression_on_local_network = Do not compress SFTP connections to servers on the local network, where compression only costs time.

## Transfer

help-transfer-mode = How files are sent: Binary sends them byte for byte, ASCII converts the line endings of text files, Auto chooses ASCII for the file names listed under Filters and binary for everything else.
help-transfer-smart_mode = In Auto mode, when a site refuses a text transfer the file is sent again in binary, and that connection stays in binary.
help-transfer-on_complete = What the program does when the queue has finished: nothing, disconnect, exit, or put the computer to sleep, hibernate it, log off or shut it down.
help-transfer-retry_failed_before_completing = Before carrying out that action, give the transfers that failed one more try.
help-transfer-confirm_completion_action = Show a countdown before carrying out that action, so that it can be cancelled.
help-transfer-retry_at_bottom = A transfer that failed goes to the bottom of the queue before it is tried again, so that the others are not held up.
help-transfer-retry_uploads = How many more times an upload that failed is tried. Zero does not retry.
help-transfer-retry_downloads = How many more times a download that failed is tried. Zero does not retry.
help-transfer-retry_site_to_site = How many more times a site to site transfer that failed is tried. Zero does not retry.
help-transfer-check_free_space = Before a download, check that the disk has room for the file, and do not start it when it has not.
help-transfer-flash_on_complete = Make the window ask for attention in the taskbar when the queue has finished.
help-transfer-remove_empty_folder_on_failure = When every upload into a new folder failed, remove the folder that was made for them and left empty.
help-transfer-follow_symbolic_links = When a folder is transferred, also go into the folders that links point to. Off, links are left out.
help-transfer-close_unused_connections = While an item uses only one of the two connected sites, close the connection to the other. It is opened again when needed.
help-transfer-remove_failed_from_queue = Take transfers that failed out of the queue instead of leaving them there marked as failed.
help-transfer-stalled_seconds = When no data moves for this many seconds, the transfer is stopped and started again from where it was. Zero waits for ever.
help-transfer-no_mode_z_on_local_network = Do not compress transfers with servers on the local network.
help-transfer-mode_z_level = How hard data is compressed in MODE Z, from 1 (fastest) to 9 (smallest).
help-transfer-no_speed_limit_on_local_network = Do not apply the speed limits to servers on the local network.
help-transfer-disk_buffer_kilobytes = How much of a download is gathered in memory before it is written to disk, from 32 to 2048 KB. Larger values write less often.
help-transfer-measure_local_folders = Add up the size of a folder of this computer while it waits in the queue, so that the queue can show how much there is to send before the folder is opened.
help-transfer-run_after_transfer = A program started after each file that was transferred. Empty starts nothing.
help-transfer-run_after_transfer_arguments = What is passed to that program; %f stands for the file that was transferred.
help-transfer-caption_transfer = The title of the window while a file is uploaded or downloaded. It can contain variables such as the file name, the percentage done and the speed.
help-transfer-caption_site_to_site = The title of the window during a site to site transfer.

## Filters

help-filters-ascii = The file names (with wildcards, such as *.txt) that Auto mode sends as text.
help-filters-skiplist = Names that are never transferred: files, folders or both, with wildcards. They are shown in the lists in the colour of skipped items.
help-filters-skiplist_enabled = Apply the skip list. Off, nothing is skipped because of its name.
help-filters-skip_empty_files = Do not transfer files of 0 bytes.
help-filters-skip_empty_folders = Do not create at the destination folders that hold nothing.
help-filters-skipped_colour = The colour in which the lists show what the skip list leaves out.
help-filters-skip_when = When the skip list applies: to what is found inside folders being transferred, to what you choose by hand, or to both.
help-filters-priority = Names transferred before the rest of their folder, in this order: for example *.sfv and *.nfo first.
help-filters-highlights = Names shown in a colour of their own in the lists, with wildcards.
help-filters-highlights_enabled = Apply the highlights.
help-filters-selective = Named sets of file masks. A transfer can be limited to one set, so that only matching files are sent.

## File transfer rules

help-rules-rules = What to do when a file is already at its destination. Each rule compares the sizes and the dates of the two files, for one kind of transfer, and says overwrite, resume, skip or ask. The first rule that matches is the one applied.
help-rules-no_match = What to do when no rule matches.
help-rules-on_error = What to do with a file whose transfer fails: try again, skip it, or ask.
help-rules-ask_timeout_seconds = When the program asks what to do with an existing file and nobody answers within this many seconds, the file is overwritten. Zero waits for an answer.
help-rules-rollback_kb = When a download is resumed, go back this many kilobytes and fetch them again, in case the end of the partial file is damaged.
help-rules-resume_binary_only = Resume only files transferred in binary mode. Text files are sent again from the start, because their size differs between systems.
help-rules-request_size_and_date = Before each transfer, ask the server for the exact size and date of the file instead of trusting the listing.
help-rules-preserve_date_upload = Give uploaded files the date they have on this computer, where the server allows it.
help-rules-preserve_date_download = Give downloaded files the date they have on the site.
help-rules-preserve_date_site_to_site = After a site to site transfer, give the file the date it has on the source site, where the destination allows it.

## Interface

help-interface-theme = Dark, light, or the one the system uses.
help-interface-panes = The two file panes side by side or one above the other.
help-interface-queue_and_status = The queue and the status window side by side or one above the other.
help-interface-folder_tree = The folder tree beside the file list or above it.
help-interface-queue_position = The queue and the status window under the file panes or above them.
help-interface-graph_position = Where the speed graph is drawn: at the bottom of the window, under the status window or under the queue.
help-interface-list_style = How the file lists are drawn: details with every column, names only, or large icons with taller rows.
help-interface-break_menu_at = How many sites the Connect menu of a pane lists before the rest goes under "More".
help-interface-speed_format = The unit speeds are shown in, or Auto to choose the one that fits.
help-interface-size_format = The unit sizes are shown in, or Auto to choose the one that fits.
help-interface-show_left_tree = Show the folder tree of the left pane.
help-interface-show_right_tree = Show the folder tree of the right pane.
help-interface-show_status = Show the status window.
help-interface-show_queue = Show the queue.
help-interface-show_raw_command_line = Show the line under the status window where commands can be typed and sent to a site.
help-interface-show_graph = Show the speed graph.
help-interface-log_timestamps = Put the time before each line of the status window.
help-interface-log_side_tags = Put before each line of the status window a tag that says which pane it belongs to: [L] or [R].

## Colours

help-colours-list_text = The colour of the names in the file lists.
help-colours-list_background = The background of the file lists.
help-colours-list_background_offline = The background of a pane that is not connected.
help-colours-bar_active = The colour of the title of the active pane.
help-colours-bar_normal = The colour of the title of the other pane.
help-colours-log_command = In the status window, the commands sent.
help-colours-log_reply_left = In the status window, the replies of the site in the left pane.
help-colours-log_reply_right = In the status window, the replies of the site in the right pane.
help-colours-log_error = In the status window, errors.
help-colours-log_info = In the status window, the notes of the program.
help-colours-log_queue_completed = In the status window, the line that says a queue has finished.
help-colours-log_url = In the status window, addresses.
help-colours-log_background = The background of the status window.
help-colours-progress_existing = In the progress bar, the part a resumed file already had.
help-colours-progress_new = In the progress bar, the part transferred now.
help-colours-progress_blend = Mix the colour of the progress bar with that of the theme, so that it does not stand out too much.

## File browser

help-file_browser-sort_local = The column the lists of this computer are sorted by when they open.
help-file_browser-sort_local_descending = Sort the lists of this computer from last to first.
help-file_browser-sort_remote = The column the lists of sites are sorted by when they open.
help-file_browser-sort_remote_descending = Sort the lists of sites from last to first.
help-file_browser-autosize_file_columns = Make the columns of the file lists as wide as their contents. Off, they keep the width you give them.
help-file_browser-autosize_queue_columns = Make the columns of the queue as wide as their contents.
help-file_browser-folders_first = Show folders before files, whatever the sort order.
help-file_browser-links_after_folders = Show links to folders right after the folders, instead of among the files.
help-file_browser-full_row_select = Mark the whole row of what is selected, not its name alone.
help-file_browser-grid_lines = Draw a line under every row of the lists.
help-file_browser-tree_auto_expand = In the folder tree, a folder you go to opens to show the folders inside it.
help-file_browser-tree_double_click = In the folder tree, one click only picks a folder and two go to it. Off, one click goes there.
help-file_browser-show_hidden_local = Show the hidden files and folders of this computer. Also in the menu of the right mouse button.
help-file_browser-show_hidden_remote = Show on sites the files whose name starts with a dot. Also in the menu of the right mouse button.
help-file_browser-folders_in_selection_size = Under each list, count the size of the selected folders in the total of the selection (the size the listing gives for the folder itself, not for what is in it).
help-file_browser-delete_to_bin = What is deleted in a pane of this computer goes to the bin of the system instead of being removed for good.

## Fonts

help-fonts-application = The size of the text of menus, buttons and windows.
help-fonts-file_list = The size of the text of the file lists and the folder trees.
help-fonts-status = The size of the text of the status window.
help-fonts-queue = The size of the text of the queue.
help-fonts-graph = The size of the figures on the graph.

## Graph

help-graph-clear_on_connect = Start the graph afresh each time a site is connected.
help-graph-monitor = When a reading of the speed is taken, once a second: all the time, only during a transfer, or only while connected.
help-graph-scale = Where the figures of the scale are written: left, right, both sides or nowhere.
help-graph-no_hint = Do not show the speed under the pointer when it passes over the graph.
help-graph-grid = The lines across the graph: none, solid or dotted.
help-graph-kind = How the speed is drawn: a line, a filled area, or a filled area with a shadow.
help-graph-maximum_kbps = The speed the top of the graph stands for. Zero lets the graph choose a round figure above the highest reading.
help-graph-colour_transfer = The colour of the line or the area of the speed.
help-graph-colour_text = The colour of the figures.
help-graph-colour_grid = The colour of the grid lines.
help-graph-colour_border = The colour of the border.
help-graph-colour_graph_background = The background of the plot itself.
help-graph-colour_background = The background around the plot.

## Site defaults

help-site-list_command = The command that asks a server for the contents of a folder. Auto chooses the best the server offers: MLSD where it exists, STAT -L on glftpd (no data connection needed), otherwise LIST.
help-site-list_parameters = What is added to the LIST command, such as -al to see hidden files. Some servers ignore it or refuse it.
help-site-cache_directories = Remember the listing of the folders already visited on a site, so that going back to one does not ask the server again. Refresh always asks.
help-site-cache_refresh_on_transfer = When a file arrives in a folder that a pane is showing, list that folder again at once.
help-site-cache_expiry_minutes = How long a remembered listing is believed. Zero keeps it until the connection ends.
help-site-character_encoding = How the file names of the site are read: UTF-8, the local 8-bit encoding, or Auto, which asks the server for UTF-8 when it offers it.
help-site-use_feat = Ask the server what it can do (FEAT) after logging in. Turn it off only for servers that fail on that command.
help-site-data_mode = How data connections are made. Passive: this computer connects to the server, which works behind most routers. Active: the server connects back to this computer.
help-site-passive_address = Which address passive connections go to: the one the server announces, the address of the site itself, or Auto, which uses the site's address when the server announces one that cannot be reached from here.
help-site-use_active_address = In active mode, tell this site the address set under Connection instead of the one of this computer.
help-site-resume_support = Whether interrupted transfers can be continued on this site. Auto finds out from the server.
help-site-resume_uploads_with_appe = Continue an interrupted upload with the APPE command, which appends to the file, instead of REST and STOR. For servers that do not accept REST for uploads.
help-site-pret = Announce each transfer with PRET before asking for a data connection. Servers with separate transfer machines, such as DrFTPD, need it; Auto sends it where the server offers it.
help-site-mode_z_list = Compress folder listings (MODE Z) when the server can.
help-site-mode_z_upload = Compress uploads when the server can.
help-site-mode_z_download = Compress downloads when the server can.
help-site-mode_z_site_to_site = Compress site to site transfers when both servers can.
help-site-connect_timeout_seconds = How long to wait for the server to answer before giving up the connection.
help-site-retry_delay_seconds = How long to wait before trying to connect again.
help-site-retry_count = How many more times a connection that failed is tried. Zero gives up at the first failure.
help-site-bind_address = The address of this computer that connections leave from, when it has several. Empty lets the system choose.
help-site-ident_user = The user name given to this site by the Ident service, instead of the one of the preferences.
help-site-send_buffer = The size of the system's send buffer for connections to this site. Default leaves the system's own.
help-site-receive_buffer = The size of the system's receive buffer for connections to this site. Default leaves the system's own.
help-site-keep_alive = While a connection is idle, send the site a command now and then so that it does not disconnect you for inactivity.
help-site-keep_alive_command = The command sent to stay connected: NOOP, PWD, a listing, or a change of folder.
help-site-keep_alive_interval_seconds = How many seconds pass between one keep alive and the next.
help-site-keep_alive_stop_after_minutes = Stop sending keep alives after this many minutes without doing anything, and let the site disconnect. Zero never stops.
help-site-noop_during_transfer = Send NOOP on the command connection while a file is moving, for routers that close a connection that stays silent during long transfers. Not recommended: a few servers handle it badly.
help-site-noop_during_transfer_interval_seconds = How many seconds pass between those NOOPs.
help-site-secure_listing = Encrypt the data connection of folder listings, when the connection to the site is encrypted.
help-site-secure_transfers = Encrypt the data connection of uploads and downloads, when the connection to the site is encrypted.
help-site-secure_site_to_site = Encrypt the data that travels between two sites.
help-site-allow_clear_site_to_site = When neither of two sites can encrypt a site to site transfer, send the data unencrypted instead of refusing the transfer.
help-site-check_data_certificate = Check that the certificate of each data connection is the one of the site. Turn it off only for servers that use a different certificate for data.
help-site-clear_command_channel = After the encrypted login, send commands unencrypted again (CCC), so that a router in between can read where data connections go. The login and the data stay encrypted. A server that refuses keeps everything encrypted.
help-site-tls_ciphers = A list of ciphers in OpenSSL's notation, for old servers that need particular ones. Setting it makes the site use the legacy TLS support.
help-site-tls_minimum_version = The oldest TLS version accepted from this site. Versions older than 1.2 are no longer safe and use the legacy TLS support.
help-site-download_limit_kbps = The fastest downloads from this site may go, in KB per second. Zero sets no limit.
help-site-upload_limit_kbps = The fastest uploads to this site may go, in KB per second. Zero sets no limit.
help-site-case_conversion_upload = Change the case of file names as they are uploaded: all lower case, all upper case, first letter upper case, or as they are.
help-site-case_conversion_download = Change the case of file names as they are downloaded.
help-site-case_conversion_site_to_site = Change the case of file names in site to site transfers.
help-site-site_to_site_method = Direct sends the data from one server straight to the other. Indirect passes it through this computer: slower, but it works between any two sites.
help-site-source_uses_active_mode = When this site is the source of a site to site transfer, it is the one that connects to the other (PORT) instead of listening.
help-site-target_uses_passive_mode = When this site is the destination of a site to site transfer, it is the one that listens (PASV) instead of connecting.
help-site-use_skiplist = Apply the skip list to this site.
help-site-skiplist = Names skipped on this site only, in addition to the general skip list.
help-site-transfer_rules = File transfer rules for this site only, tried before the general ones.
help-site-synchronized_browsing = Turn synchronized browsing on as soon as this site is connected: the two panes then enter and leave folders together.
help-site-http_url = The web address that corresponds to the web root of the site. With it, "Copy URL" gives the web address of files under that folder.
help-site-http_root_path = The folder of the site that the web address above shows.
help-site-sftp_compression = Compress the SFTP connection. It helps on slow lines and costs time on fast ones.
help-site-sftp_ciphers = Ciphers for this site only, in order of preference, instead of those of the preferences.
help-site-sftp_macs = Integrity algorithms for this site only, in order of preference.
help-site-sftp_server = The program started on the server for SFTP, instead of its standard subsystem. For servers where sftp-server is in an unusual place or must run through sudo.
help-site-kill_ghost_logins = When glftpd refuses a login because the account is connected too many times, log in again as "!user", which makes the server close the connections of that account that are stuck.
