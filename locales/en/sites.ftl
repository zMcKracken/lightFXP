# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Site Manager
sites-search-hint = Search sites
sites-new-site = New Site
sites-new-group = New Group
sites-options-search-hint = Search options
sites-inherited = Inherited from { $from }
sites-legacy-warning = This site uses legacy encryption that is no longer considered secure.

## Sections

sites-section-general = General
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Transfer
sites-section-sftp = SFTP
sites-section-bookmarks = Bookmarks

## General

sites-field-name = Site name
sites-field-connection-type = Connection type
sites-conn-ftp = FTP (unencrypted)
sites-conn-ftpes = FTP with explicit TLS (AUTH TLS)
sites-conn-ftps-implicit = FTP with implicit TLS
sites-conn-sftp = SFTP over SSH
sites-field-address = Address
sites-field-port = Port
sites-field-login-type = Login type
sites-login-normal = Normal
sites-login-anonymous = Anonymous
sites-login-prompt = Ask for password
sites-login-key = Key based
sites-field-user = User name
sites-field-password = Password
sites-field-remote-path = Remote path
sites-field-local-path = Local path
sites-field-notes = Notes

## FTP

sites-field-list-command = List command
sites-list-auto = Auto detect
sites-field-data-mode = Data connection mode
sites-data-global = Use global setting
sites-data-passive = Passive (PASV)
sites-data-active = Active (PORT)

## TLS

sites-field-secure-listing = Secure file listing
sites-field-secure-transfers = Secure file transfers
sites-field-secure-fxp = Secure site-to-site transfers

## Transfer

sites-field-fxp-method = Site-to-site method
sites-fxp-direct = Direct (FXP)
sites-fxp-indirect = Indirect (through this computer)
sites-field-fxp-source-active = As source, use active mode (PORT)
sites-field-fxp-target-passive = As target, use passive mode (PASV)

## Site Manager with stored sites, and the vault

sites-conn-ftpes-ssl = FTP with explicit TLS (AUTH SSL)
sites-login-agent = Key held by an SSH agent
sites-field-addresses-hint = One per line: host or host:port
sites-field-account = Account
sites-section-connection = Connection
sites-global = Global ({ $value })
sites-custom = Custom
choice-yes = Yes
choice-no = No
sites-field-list-parameters = List parameters
sites-list-params-default = None
sites-list-params-hidden = Show hidden files (-al)
sites-list-params-custom = Custom parameters
sites-field-passive-address = Passive mode address
sites-passive-auto = Auto detect
sites-passive-site = Always the site's address
sites-passive-announced = As the server announces it
sites-field-appe = Use APPE to resume uploads
sites-field-use-feat = Ask the server for its features (FEAT)
sites-field-pret = Send PRET before transfers
sites-pret-auto = When the server needs it
sites-pret-always = Always
sites-pret-never = Never
sites-field-allow-clear-fxp = Allow unencrypted site-to-site when encryption is impossible
sites-field-check-data-cert = Check the certificate of data connections
sites-field-tls-min = Lowest TLS version
sites-field-certificates = Server certificate
sites-certificates-count = { $count } accepted
sites-certificates-reset = Forget
sites-field-host-keys = Host key
sites-field-private-key = Private key
sites-field-connect-timeout = Connect timeout (seconds)
sites-field-retry-delay = Retry delay (seconds)
sites-field-retry-count = Retry count
sites-field-bind-address = Bind socket to IP
sites-delete = Delete
sites-delete-confirm = Really delete?
sites-duplicate = Duplicate
sites-none-selected = Select a site, or create one.
sites-saved = Saved.
sites-unsaved = Save the changes to { $name }?
action-discard = Discard
sites-group-note = Group: its options apply to the sites inside
sites-group-rename = Group name
sites-error-name = A name is needed.
sites-error-address = The site needs an address such as host or host:port.
sites-error-port = The port must be a number between 1 and 65535.
sites-error-duplicate = That name is already taken there.
sites-error-storage = Could not save: { $reason }
sites-password-locked = Unlock the vault to see or store the password
sites-password-no-vault = Create the vault to store a password
vault-create-title = Create the vault
vault-unlock-title = Unlock the vault
vault-explain = Passwords are kept encrypted under one master password. If it is forgotten, they cannot be recovered.
vault-master-password = Master password
vault-repeat = Repeat it
vault-create = Create
vault-unlock = Unlock
vault-mismatch = The two passwords differ.
vault-empty = The master password cannot be empty.
vault-wrong = Wrong master password.
password-title = Password needed
password-question = Password for { $site }
vault-remember = Remember it in the system's credential store
