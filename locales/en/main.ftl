# SPDX-License-Identifier: GPL-3.0-or-later
# English is the source locale: add new messages here first.

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Session
menu-session-quick-connect = Quick Connect…
menu-session-new = New Session
menu-session-exit = Exit
tray-show = Show LightFXP
menu-sites = Sites
menu-sites-manager = Site Manager…
menu-sites-key-manager = Key Manager…
menu-sites-import = Import Sites…
menu-queue = Queue
menu-queue-transfer = Transfer Queue
menu-queue-load = Load Queue…
menu-queue-save = Save Queue…
menu-queue-clear = Clear Queue
menu-commands = Commands
menu-commands-raw = Raw Command…
menu-commands-edit = Edit Commands…
menu-tools = Tools
menu-tools-compare = Compare Folders
menu-tools-find = Find Files on Server…
menu-tools-sync-browsing = Synchronized Browsing
menu-tools-schedule = Schedule…
menu-tools-preferences = Preferences…
menu-view = View
menu-view-theme-dark = Dark Theme
menu-view-theme-light = Light Theme
menu-view-language = Language
menu-view-status = Status Window
menu-view-queue = Queue Window
menu-view-raw = Raw Command Line
menu-view-graph = Transfer Graph
menu-view-left-tree = Left Folder Tree
menu-view-right-tree = Right Folder Tree
tree-expand = Show the folders in { $name }
tree-collapse = Hide the folders in { $name }
menu-more = More
log-view-session = Session
log-view-transfers = Transfers and errors
graph-now = Speed now: { $speed }. Top of the graph: { $top }.
graph-hint = { $speed }, { $seconds } s ago
menu-help = Help
menu-help-about = About { -brand }
menu-help-updates = Check for Updates…
updates-title = Updates
updates-checking = Looking for a newer version…
updates-available = LightFXP { $version } is available. This is { $running }.
updates-latest = This is the latest version ({ $running }).
updates-failed = The check for updates could not be made: { $reason }
updates-open = Open the download page

## Actions

action-ok = OK
action-cancel = Cancel
action-connect = Connect
action-disconnect = Disconnect
action-abort = Abort
action-refresh = Refresh
action-transfer = Transfer
action-queue = Queue
action-save = Save
action-close = Close

## Toolbar

toolbar-quick-connect-hint = host:port or ftp://, ftpes://, sftp:// address
transfer-mode = Transfer mode
transfer-mode-auto = Auto
transfer-mode-binary = Binary
transfer-mode-ascii = ASCII

## File panes

pane-local = Local
pane-queue = Queue
pane-status = Status
pane-not-connected = Not connected
pane-secure = Encrypted connection ({ $protocol })
pane-insecure = Unencrypted connection
pane-path-hint = Folder path
pane-summary = Folders: { $folders } · Files: { $files } · { $size }
pane-selected = { $count } selected · { $size }
column-name = Name
column-size = Size
column-modified = Modified
column-permissions = Permissions
column-owner = Owner

## Queue

queue-items =
    { $count ->
        [one] { $count } item in queue
       *[other] { $count } items in queue
    }
queue-column-route = Route
queue-column-progress = Progress
queue-kind-download = Download
queue-kind-upload = Upload
queue-kind-fxp = Site to site
queue-state-pending = Waiting
queue-state-done = Done
queue-state-failed = Failed

## Status bar

status-idle = Idle
status-transferring = Transferring { $name } at { $speed }

## Live session

queue-kind-copy = Local copy
action-up = Parent folder
action-delete = Delete
action-rename = Rename
action-new-folder = New folder
action-show-hidden = Show hidden files
action-copy-url = Copy URL
pane-connect = Connect
pane-connect-hint = Choose what this panel shows: the files of this computer, or a site. With a site in each panel, files go straight from one site to the other (FXP).
pane-show-local = Files of this computer
pane-no-sites = No sites stored yet
about-description = FTP, FTPS, SFTP and site-to-site (FXP) client
about-version = Version { $version }
about-licence = Free software: you may redistribute and modify it under the terms of the GNU General Public License, version 3 or any later version. It comes with no warranty.
files-delete-one = Delete { $name }?
files-delete-many = Delete the { $count } selected items?
files-delete-note = Folders are deleted with everything in them.
files-delete-bin = They go to the bin of this computer.
files-rename-label = New name
files-new-folder-label = Folder name
raw-command-hint = Raw command for the active pane
toolbar-password-hint = Password
certificate-title = Unknown certificate
certificate-question = The server { $host } presented a certificate that is not trusted.
certificate-reason = Reason: { $reason }
certificate-fingerprint = SHA-256 fingerprint
certificate-trust = Trust and connect
encryption-title = Outdated encryption
encryption-question = The server { $host } offers only encryption that is no longer considered secure.
encryption-explanation = It has no protocol version or cipher in common with what LightFXP uses by default. The legacy backend (OpenSSL) can still reach it with old TLS versions and ciphers, which protect what passes over the connection less well.
encryption-kept = The choice is kept with the site: Site Manager, TLS, minimum protocol version.
encryption-once = The choice holds for this connection only.
encryption-accept = Connect anyway
hostkey-title = Unknown host key
hostkey-question = The SFTP server { $host } presented a host key that has not been seen before.
hostkey-changed-title = Host key changed
hostkey-changed-text = The host key of { $host } is not the one accepted before. Someone may be intercepting the connection, so nothing was sent. If the site really changed its key, forget the old one in the Site Manager and connect again.
status-address-invalid = Not a site address: { $reason }

menu-queue-stop = Stop after current transfer
queue-kind-action = Action
queue-state-skipped = Skipped
queue-remove = Remove from queue
queue-move-top = Move to top
queue-move-up = Move up
queue-move-down = Move down
queue-move-bottom = Move to bottom
queue-open-source = Open source folder
queue-open-target = Open target folder
queue-reset = Try again
queue-mark-failed = Mark as failed
queue-reset-all-failed = Try all failed again
queue-clear-failed = Remove all failed
queue-confirm-remove =
    { $count ->
        [one] Remove this item from the queue?
       *[other] Remove { $count } items from the queue?
    }
queue-confirm-clear = Remove everything from the queue?
ask-title = File already exists
ask-question = { $name } is already at the destination.
ask-source = Source: { $size }
ask-target = Destination: { $size }
ask-timeout = Without an answer it is overwritten after { $seconds } s.
ask-overwrite = Overwrite
ask-resume = Resume
ask-rename = Rename the old one
ask-skip = Skip

import-title = Import from FlashFXP
import-folder = FlashFXP's data folder (the one with Sites.dat)
import-look = Look
import-go = Import
import-found = Found: { $sites } sites, { $quick } quick connections, { $queues } queues.
import-done = Imported { $sites } sites. { $passwords } passwords are now in the vault.
import-no-vault = { $passwords } passwords were not imported: the vault is locked or does not exist. Unlock it and import again.
import-left-out = Left out: { $name } ({ $reason })
import-not-understood = { $file }: settings not understood yet and not imported: { $names }
import-queue-saved = Queue { $name } saved among the queues.
import-warning = FlashFXP keeps passwords in a form anyone can read. Once everything is here, delete the copy of its files.

proxy-password-title = Proxy password
proxy-password-question = The proxy { $proxy } asks for its password.

keys-title = Key Manager
keys-empty = No keys yet.
keys-locked = Keys are kept in the vault: unlock it, or create it, to manage them.
keys-name = Name
keys-kind = Type
keys-generate = Generate
keys-import = Import
keys-file = Key file
keys-passphrase = Passphrase of the file, if it has one
keys-public = Public key: copy this line into the authorized keys of the site
keys-show-public = Show public key
keys-name-taken = There is already a key with this name.
keys-no-name = The key needs a name.
keys-done = Key { $name } is in the vault.

commands-title = Custom commands
commands-command = Command
commands-menu = Menu (levels separated by /)
commands-shortcut = Shortcut
commands-add = Add a command
commands-unsupported = "{ $step }" in a custom command is not available yet.
commands-run = Run

exit-title = Exit LightFXP?
exit-during-transfer = A transfer is under way: exiting now stops it.
exit-with-queue = There are still items in the queue.
exit-confirm = Exit

## Server file search

search-title = Find Files on Server
search-site = Site: { $site }
search-name = Name
search-look-in = Look in
search-type = Type
search-type-all = Files and folders
search-type-files = Files
search-type-folders = Folders
search-size-least = Size at least (KB)
search-size-most = Size at most (KB)
search-depth = Depth (0 = no limit)
search-follow-links = Follow links to folders
search-date = Changed:
search-date-all = any time
search-date-days = in the last days:
search-date-months = in the last months:
search-date-between = between
search-date-from = from
search-date-to = to
search-start = Search
search-stop = Stop
search-looking = Looking in { $folder }
search-ended = { $found } found in { $folders } folders
search-ended-stopped = Stopped: { $found } found in { $folders } folders
search-unreadable = { $count } folders could not be listed
search-bad-number = Sizes, depth and counts must be whole numbers.
search-bad-date = Dates are written as YYYY-MM-DD.
search-no-site = Connect a panel to a site first.
search-go-to = Go to folder
search-column-folder = Folder

## Schedule of the queue

schedule-title = Schedule the Queue
schedule-about = The queue starts by itself at the moment given, as long as LightFXP is running then.
schedule-start = Start on
schedule-at = at
schedule-on-complete = When the transfer is complete
schedule-as-preferences = As the preferences say
schedule-stop = Stop the queue if not completed by
schedule-set = Schedule
schedule-remove = Remove the schedule
schedule-in-force = The queue starts on { $date } at { $time }
schedule-in-force-stop = and is stopped on { $date } at { $time } if it has not finished
schedule-none = No schedule: the queue starts when you start it.
schedule-bad-moment = Dates are written as YYYY-MM-DD and times as HH:MM.
schedule-stop-before-start = The queue cannot be stopped before it is started.

## View and edit

action-view = View
action-edit = Edit
menu-tools-edits = Files Being Edited…
menu-tools-clipboard = URL Clipboard Monitor
clipboard-title = Address copied
clipboard-ask = An address of a site was copied, and both panes are in use. Connect the right pane to it? The site it shows now will be left.
clipboard-connect = Connect the right pane
clipboard-ignore = Ignore
clipboard-taken = Address copied: { $address }
clipboard-queued = Copied address: { $name } added to the queue
clipboard-not-found = Copied address: { $name } is not there
edits-title = Files Being Edited
edits-none = No file of a site is open for viewing or editing.
edits-state-fetching = Fetching
edits-state-unchanged = Open
edits-state-changed = Changed here
edits-state-uploading = Uploading
edits-state-uploaded = Uploaded
edits-state-failed = Failed
edits-upload = Upload
edits-open = Open
edits-forget = Forget
edits-history = Edited before
edits-clear-history = Clear
edits-changed-title = File Changed
edits-changed-question = { $name } was saved. Upload it to { $site }?
edits-not-now = Not now
edits-site-gone = The panel no longer shows { $site }: connect it again to upload.
edits-open-failed = Could not be opened: { $reason }
text-read-only = Read only
text-not-text = Not text: shown as well as it can be, and not editable here.
text-too-large = Too large to show here.
text-unreadable = The file could not be read.

## Space used on a server

menu-tools-space = Space Used on Server…
space-title = Space Used on Server
space-start-in = Start in
space-calculate = Calculate
space-total = { $files } files in { $folders } folders: { $size }
space-stopped = Stopped before the end: the figures are of what was counted.
space-files-here = (files in this folder)
space-column-files = Files
space-column-folders = Folders
space-no-folder = Say which folder to start in.
search-busy = This site is being searched already: wait for that to end, or stop it.

## Queues kept as files

queue-restore-title = Queue From Last Time
queue-restore-question =
    { $count ->
        [one] One item was left in the queue last time. Put it back?
       *[other] { $count } items were left in the queue last time. Put them back?
    }
queue-restore-yes = Restore
queue-restore-delete = Delete them
queue-restore-later = Not now
queue-restore-delete-question = Delete the queue left from last time? This cannot be undone.
queue-delete-saved-question = Delete the saved queue { $name }? This cannot be undone.
queue-delete-saved-go = Delete
queue-save-title = Save Queue
queue-save-name = Name
queue-save-empty = The queue is empty: there is nothing to save.
queue-save-no-folder = This profile is not kept on disk: there is nowhere to save a queue.
queue-save-bad-name = A name is made of letters, digits, spaces, dots, dashes and underscores.
queue-saved =
    { $count ->
        [one] One item saved as { $name }
       *[other] { $count } items saved as { $name }
    }
queue-load-title = Load Queue
queue-load-none = No saved queues.
queue-load-go = Load

## End of the queue, and the welcome of a site

completion-title = Queue Completed
completion-question = { $action } in { $seconds } seconds.
completion-now = Do it now
login-message-title = Message from { $site }
