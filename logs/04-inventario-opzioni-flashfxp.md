# 04 — Inventario delle opzioni di FlashFXP

Elenco di ogni opzione e funzione di FlashFXP da replicare in LightFXP. È il riferimento per la fase 6 (ogni opzione diventa una chiave di configurazione) e per la fase 11 (ogni opzione è raggiungibile dall'interfaccia).

**Lingua.** Il corpo è in inglese di proposito: le etichette vanno riportate esattamente come compaiono in FlashFXP, e sono le stesse che un utente cercherà.

**Come è stato costruito.** Ricerca del 2026-11-29 sulla guida ufficiale di FlashFXP (copia statica della 4.4 letta per intero, più gli snapshot d'archivio della guida 5.x) e sullo storico completo delle versioni da 1.x a 5.4.0.3970. Il sito flashfxp.com rifiuta i client automatici, quindi non è stato letto direttamente.

**Affidabilità.** Ogni voce ha un marcatore: `[V]` letta in una fonte durante la ricerca (489 voci), `[M]` da memoria e non verificata (13), `[?]` incerta o contraddittoria (33). Le voci `[M]` e `[?]` non vanno implementate alla cieca: la sezione "Gaps" in fondo dice come chiuderle, quasi sempre con una sola esecuzione di FlashFXP 5.4.

## Cosa cambia rispetto alle ipotesi iniziali del piano

Punti in cui l'inventario ha corretto ciò che si dava per scontato. I documenti 02, 03, 06 e 07 sono già allineati.

| Ipotesi iniziale | Cosa risulta | Conseguenza |
|------------------|--------------|-------------|
| Le regole "file esistente" sono una griglia download/upload/FXP × più piccolo/uguale/più grande | Dalla 4.x sono una **lista ordinata di regole** (Size, Date, Transfer, Action); vince la prima che corrisponde. Azioni: Ask, Overwrite, Skip, Resume, Rename | Il motore implementa la lista ordinata. "Rename" rinomina il file già presente, non quello in arrivo |
| `Sites.dat` è cifrato e va decodificato a fatica | È un **INI in chiaro** con le password offuscate da uno XOR a chiave fissa e nota. Diventa davvero cifrato solo con la "Application Password Protection" attiva | L'import dei siti è semplice. Con la protezione attiva si chiede all'utente di disattivarla in FlashFXP prima di importare |
| Il relay attraverso il client è un'estensione di LightFXP | FlashFXP ha già il metodo **"Indirect (protocol independent)"** per sito, che passa da un file temporaneo | Il relay è una funzione da replicare, non un'aggiunta. LightFXP lo fa in streaming senza file temporaneo |
| FlashFXP gestisce trasferimenti simultanei | **Un trasferimento alla volta** per istanza; il parallelismo si ottiene aprendo più istanze | I trasferimenti simultanei in LightFXP sono un'estensione, spenta di default |
| FXP protetto con `SSCN` oppure `CPSV` | Solo **`SSCN`** è documentato; `CPSV` non compare né nella guida né nello storico | LightFXP supporta entrambi: `CPSV` è un'estensione utile con i server che non hanno `SSCN` |
| Esiste un'opzione "metodo FXP alternativo" e una "usa PRET" | Non esistono come caselle. Ci sono due caselle per sito che invertono il lato passivo, lo scambio automatico in caso di errore, e `PRET` inviato da solo quando il server lo annuncia | Stesso comportamento, più un'opzione esplicita per forzare `PRET` come estensione |
| Chiusura delle sessioni fantasma (`!utente`) e comando `IDNT` | Non sono funzioni di FlashFXP. `IDNT` lo invia il bouncer, non il client | `IDNT` tolto dal piano. Il login `!utente` di glftpd resta come estensione opzionale |

## Estensioni di LightFXP rispetto a FlashFXP

Funzioni che FlashFXP non ha e che il piano aggiunge. Tutte opzionali e spente di default dove cambiano il comportamento.

- `CPSV` per l'FXP protetto.
- Trasferimenti simultanei su più connessioni dello stesso sito.
- Relay in streaming, senza file temporaneo.
- Login `!utente` per chiudere le sessioni fantasma su glftpd.
- Opzione per forzare `PRET` anche se il server non lo annuncia.
- TLS 1.3. FlashFXP si ferma a TLS 1.2.
- Vault con crittografia autenticata moderna al posto dell'offuscamento XOR.
- CLI senza interfaccia sullo stesso motore.

---

Target: FlashFXP 5.4.x (OpenSight Software), with 4.4 as the fully-documented baseline. Complete: sections 0-10 plus Sources and Gaps. (Section 3 Quick Connect and section 4 Queue are written out of numeric order, in the priority order requested.)

Confidence markers: `[V]` verified in a source read this session, `[M]` from memory (unverified this session), `[?]` uncertain / contradictory.

## 0. How to read this file

- Primary source is the official FlashFXP help file. Two copies were read: (a) the static mirror at documentation.help/FlashFXP (help build dated June 2013, i.e. FlashFXP 4.4; 115 topics, all read in full), (b) Wayback Machine snapshots of flashfxp.com/webhelp/Topics/*.htm (snapshots 2015-2025, i.e. the 5.x help). The live flashfxp.com site answers automated clients with a Cloudflare challenge (HTTP 403), so it was not read directly.
- Where an item is tagged `[V]` with no further note, it is quoted from the help file. Items verified only in the 4.4 help carry `[V]`; where the 5.x help or the 5.x changelog differs this is stated in the row.
- "Default" is filled only when a source states it. An empty default means "not stated in any source read", not "off".
- Labels are reproduced as printed in the help (including its inconsistent capitalisation). The help prints control types as icons; these are mapped to: checkbox / dropdown / input (text or number) / button.

## 1. Options > Preferences (F6)

Real tree as documented (help navigation path "Main Window > Dialogs > Preferences"): [V]

```
Preferences
├─ General
│   ├─ Options
│   ├─ Actions
│   ├─ Confirmations
│   ├─ Live Update
│   ├─ Logging
│   ├─ Sound Events
│   └─ View and Edit File
├─ Connection
│   ├─ FTP
│   ├─ Ident
│   ├─ Keep Alives
│   ├─ Proxy
│   └─ SFTP Encryption
├─ Transfer
│   ├─ Options
│   ├─ FTP - MODE Z   (called "Compression" in cross-references)
│   ├─ Speed Limits
│   └─ Taskbar Caption
└─ Interface
    ├─ Colors
    ├─ File Browser
    ├─ Fonts
    ├─ Graph
    └─ Toolbar
```

Not in Preferences (separate dialogs under the Options menu): File Transfer Rules, Filters (ASCII / Skip List / Priority List / Highlights), File Associations, Language. See sections 4 and 6. There is no "Security/SSL" or "Advanced" page in Preferences; SSL options are per site (section 2) and the certificate/key store is Sites > Key Manager (section 9).

### 1.1 General

| Label | Type | Default | What it does | Conf |
|---|---|---|---|---|
| Anonymous FTP E-mail Address | text | | Sent as PASS for anonymous logins | [V] |
| Session status window line limit | number | | Max lines kept in the status (log) pane | [V] |
| Quick Connect sites to keep in history | number | 50 (stated on the Quick Connect page) | Size of Quick Connect history | [V] |
| Default download folder | text + "Use last working folder" / Browse | | Start folder of local pane; falls back to user Documents if missing | [V] |
| Queue: Display restore queue dialog on startup | checkbox | | Shows Restore Queue dialog only if an incomplete auto-saved queue exists | [V] |
| Queue: Auto Save queue on change | checkbox | | Writes a temporary queue file, at most once per minute | [V] |
| Queue: Auto save queue on exit | checkbox | on ("Auto-Save checked (the default value)" per Session menu page) | Writes temporary queue file at exit | [V] |

### 1.2 General > Options

| Label | Type | Default | What it does | Conf |
|---|---|---|---|---|
| High color toolbars | checkbox | | Otherwise 16-colour icons | [V] |
| Minimize to system tray | checkbox | | | [V] |
| Tab key switches between file lists (v2.x style) | checkbox | | | [V] |
| Extended taskbar tray tooltip window | checkbox | | | [V] |
| Activate FlashFXP window on connect | checkbox | | | [V] |
| Pop up window for login messages | checkbox | | Shows server welcome/login banner in a popup (always also in status window + log) | [V] |
| Open Site Manager on Startup | checkbox | | | [V] |
| Start with Error/Transfer Status | checkbox | | Start on the error/transfer status view instead of the session status view | [V] |
| Remember last used site in Site Manager | checkbox | | | [V] |
| Enter folder after create | checkbox | | After MKD (or local mkdir) also CWD into it | [V] |
| Interpret ; as raw command delimiter | checkbox | | Raw command input may hold several commands separated by `;` | [V] |
| Include Quick Connect sites in history | checkbox | | | [V] |
| Security: Reveal password when selecting password field | checkbox | | Can be force-disabled by registry lock-down `DisableRevealPass` | [V] |

### 1.3 General > Actions

| Label | Type and choices | Default | Conf |
|---|---|---|---|
| Drag Drop > Drag Drop | dropdown: queue / transfer | transfer | [V] |
| Drag Drop > Drag drop from Explorer | dropdown: (nothing) / queue / transfer | transfer | [V] |
| Drag Drop > Local to Local | dropdown: move / copy | move | [V] |
| Mouse Click: Double Click > Local File Listing | dropdown: (nothing) / queue / transfer / edit file / execute file | execute file | [V] |
| Mouse Click: Double Click > Remote File Listing | dropdown: (nothing) / queue / transfer / view file / edit file | (nothing) | [V] |
| Mouse Click: Double Click > Queue List | dropdown: (nothing) / open source folder / open target folder / open source and target folders | (nothing) | [V] |
| Keyboard: Enter Key > Local File Listing | same choices as double click local | execute file | [V] |
| Keyboard: Enter Key > Remote File Listing | same choices as double click remote | (nothing) | [V] |
| Advanced > URL Clipboard Monitor | dropdown: Off / On / Use previous setting | On | [V] |
| Advanced > Internet Explorer Plugin | dropdown: Disabled / Enabled with prompt / Enabled no prompt | set by installer | [V] |

### 1.4 General > Confirmations

All checkboxes, group "Prompts": Delete files/folders (nested remote directory deletion is always confirmed); Moves files/folders; Clear Queue; Delete queue items; Exit with non empty queue; Exit during transfer; Saves site changes in Site Manager; Delete queue in the restore queue. Group "Advanced": Restore FlashFXP for confirmations. All [V]; defaults not stated.

### 1.5 General > Live Update

| Label | Type | Notes | Conf |
|---|---|---|---|
| Auto check for update, every N days | checkbox + number 1-30 | | [V] |
| Release type | dropdown: Stable / Beta and Stable | | [V] |
| Connections Type | dropdown: Direct / Automatically detect web proxy settings / Use the following web proxy settings | Only for the update check | [V] |
| Address, Port, User, Password | text | HTTP proxy for update check | [V] |

### 1.6 General > Logging

| Label | Type | Notes | Conf |
|---|---|---|---|
| Enable Global logging | checkbox | Disk logging master switch | [V] |
| Store logs in unique session folders | checkbox | `<path>\Session\<yyyy>-<mm>-<dd>_<hh>.<mm>.<ss>\` | [V] |
| Number of logs to store on disk (0 = unlimited) | number 1-10000 | | [V] |
| Limit session log size (MB) | checkbox + number 1-1000 | | [V] |
| Log Folder / Browse; Open log folder; Delete logs | text + buttons | | [V] |
| Server: Session | checkbox | `session.log` = every command sent and reply received | [V] |
| Server: Upload / Download / Site to Site | 3 checkboxes | Which transfer kinds are logged | [V] |
| File Transfer: Successful / Failed / Skipped / Summary | 4 checkboxes | `transfer.log`, `fail.log`, `skip.log`, `summary.log` | [V] |

### 1.7 General > Sound Events

"Enable Sound Events" checkbox plus an Event/File table (wav path per event, browse, play). Events: Connect; Disconnect; Connection Lost; Queue Complete; Error; File Exists; Keep Alive Sent; Transfer Error; Schedule Start; Schedule End; Server File Search Completed; Calculate Server Space Used Complete; Remote Edit Upload Complete. [V]

### 1.8 General > View and Edit File

| Label | Type and choices | Conf |
|---|---|---|
| Default file viewer / Browse | dropdown incl. "Internal editor" | [V] |
| Default file editor / Browse | dropdown incl. "Internal editor" | [V] |
| Remote Edit > Default action on save | dropdown: (nothing) / Upload / Prompt / Legacy Prompt | [V] |
| Show the active edits window when editing a file | checkbox | [V] |
| Remember edit history | checkbox | [V] |
| Include "Edit and Upload" in edit history | checkbox | [V] |

Windows file associations and FlashFXP's own File Associations dialog take priority over these defaults. [V]

### 1.9 Connection

| Label | Type and choices | Default | Protocol effect | Conf |
|---|---|---|---|---|
| Connection Connect timeout | number (seconds) | | Socket/command timeout | [V] |
| Connect retry delay | number (seconds) | | Delay between failed connection attempts | [V] |
| Connect retry count | number | | Attempts before giving up | [V] |
| Bind Socket to IP | dropdown: Default (0.0.0.0) / each enumerated local IP | Default | Local bind address for control+data sockets | [V] |
| Network friendly QoS | dropdown: Disabled / Enabled | | Sets IP TOS on sockets | [V] |
| Folder Cache: Enable Cache | checkbox | | Listings kept in a cache file | [V] |
| Folder Cache: Refresh on file transfer | checkbox | | Re-LIST a cached folder before queuing its contents | [V] |
| Folder Cache: Expire after N Minutes | checkbox + number 1-99999999999 | 30 | | [V] |
| TCP/IP Buffer Size: Send | dropdown: default / auto / 4KB ... 1024KB | default | SO_SNDBUF | [V] |
| TCP/IP Buffer Size: Receive | dropdown: default / auto / 4KB ... 1024KB | default | SO_RCVBUF | [V] |
| Character Encoding | dropdown: Auto / ANSI / UTF-8 (iso-8859-1/Latin-1) | | Auto = detect; UTF-8 implies OPTS UTF8 ON when FEAT lists UTF8 (the OPTS detail is [M]) | [V] |

The help says the vendor recommends 128KB or 256KB buffers for speed and that the buffer size cannot be changed while connected. [V]

### 1.10 Connection > FTP

| Label | Type and choices | Default | Protocol effect | Conf |
|---|---|---|---|---|
| Data Connection Mode | dropdown: Passive Mode (PASV) / Active Mode (PORT) | | Global default data mode | [V] |
| Active Mode (PORT): Limit Local Port Range | checkbox | | | [V] |
| Minimum / Maximum | numbers 1-65535 | | Listening port range for PORT; help recommends >= 50000 and >= 1000 ports | [V] |
| Force active mode to use local IP | checkbox + text/dropdown | | IP sent in PORT. Accepts a static IP, a dynamic-DNS hostname, or an "IP lookup" URL (`http://iplookup.flashfxp.com` or any page returning the caller IP as text) | [V] |
| Use this IP only for non-port 21 and SSL/TLS connections | checkbox | | Applies the forced IP only where a NAT helper cannot rewrite PORT (encrypted control channel or non-standard port) | [V] |
| List Parameters | dropdown: Default / Show Hidden files (-al) / Custom (free text) | | `LIST`, `LIST -al`, or `LIST <custom>` | [V] |

### 1.11 Connection > Ident

| Label | Type | Default | Notes | Conf |
|---|---|---|---|---|
| Enable Ident | checkbox | | Built-in RFC 1413 ident server | [V] |
| Enable only when connecting | checkbox | | Listener opened only during connect/login | [V] |
| User ID | text | | Valid chars `. 0-9 A-Z _ - a-z`. Can be overridden per site ("Ident User ID") | [V] |
| System | text | UNIX implied | Reply system field | [V] |
| Port | number | 113 | Listening port | [V] |

### 1.12 Connection > Keep Alives

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| Enable Global keep Alives | checkbox | | | [V] |
| Keep Alives Command | dropdown: NOOP / PWD / LIST / CWD / Refresh | NOOP | LIST opens a data connection; Refresh = LIST + update pane | [V] |
| Interval (seconds) | number 1-72000 | 120 | | [V] |
| Stop sending Keep Alives after N minutes | checkbox + number 1-72000 | | | [V] |
| Send NOOP command during transfer. (not recommended) | checkbox | | NOOP on the control channel while data is flowing; interval is INI-only `[proxy] SKAI` (45 s) | [V] |

### 1.13 Connection > Proxy

A list of named proxy profiles with Add / Delete / Edit / Make Default. One profile is the global default; each site can override (Site Manager > General > Proxy Server). Fields: Name, Type, Host, Port, User, Password, Prompt (checkbox: ask for password at connect). Types are listed in section 8. [V]

### 1.14 Connection > SFTP Encryption

Two ordered check-lists, "Ciphers" and "MACs": only checked entries are offered, in the listed order. The help does not enumerate the algorithms. [V] (structure) / see section 9 for names.

### 1.15 Transfer

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| Transfer Mode (default) | dropdown: ASCII / Binary / Auto | Auto ("the preferred (and default)") | Auto = ASCII for names matching Filters > ASCII, else binary (TYPE A / TYPE I) | [V] |
| Use smart mode handling when auto is selected | checkbox | | Send TYPE only when the type actually changes | [V] |
| On Transfer Complete (default) | dropdown: Idle / Disconnect Site(s) / Quit FlashFXP / Hang up / Hang up the quit FlashFXP / Hang up then turn off computer / Turn off computer / Log off computer / Hibernate (if supported) / Sleep (if supported) | Idle | Same list as command-line `-c0`..`-c9` | [V] |
| Reset and retry failed transfers | checkbox | | Failed items are reset and retried before the completion action fires | [V] |
| Show confirmation | checkbox | | Countdown dialog before the completion action | [V] |
| Retry Failed Transfers: Move to the bottom of queue before retrying | checkbox | | | [V] |
| Retry Failed Transfers: Upload N Times | checkbox + number | | | [V] |
| Retry Failed Transfers: Download N Times | checkbox + number | | | [V] |
| Retry Failed Transfers: Site to Site N Times | checkbox + number | | | [V] |

Changing the default transfer mode needs a restart to apply. [V]

### 1.16 Transfer > Options

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| Check for free space before download | checkbox | | Insufficient space marks the item failed | [V] |
| Flash window on transfer complete | checkbox | | | [V] |
| Advanced: Remove empty folder on upload failure | checkbox | | RMD of folders FlashFXP created that stayed empty | [V] |
| Advanced: Follow symbolic links recursively | checkbox | | Off = symlinked folders are not transferred (loop protection) | [V] |
| Advanced: Use APPE to resume uploads | checkbox | off (default is REST + STOR) | Per-site override exists | [V] |
| Advanced: Close unused server connections during transfer | checkbox | | | [V] |
| Advanced: Remove failed transfers from queue | checkbox | | | [V] |
| Stalled Transfers: Restart transfer if no data is transferred for N seconds | checkbox + number | 60 | | [V] |
| Filename Case Conversion: Upload | dropdown: Don't convert / Lowercase / Uppercase / First letter uppercase | | | [V] |
| Filename Case Conversion: Download | same | | | [V] |
| Filename Case Conversion: Site to Site | same | | | [V] |

### 1.17 Transfer > FTP - MODE Z (compression)

| Label | Type | Notes | Conf |
|---|---|---|---|
| List | checkbox | MODE Z for listings | [V] |
| Download | checkbox | MODE Z for RETR | [V] |
| Upload | checkbox | MODE Z for STOR (level = INI `Zlib_Level` 1-9) | [V] |
| FXP | checkbox | Both servers must support MODE Z | [V] |
| Disable for local network servers | checkbox | | [V] |
| SFTP: Enable Compression | checkbox | zlib at SSH level | [V] |
| SFTP: Disable for local network transfers | checkbox | | [V] |

### 1.18 Transfer > Speed Limits

Enable download speed limit N KB/s (checkbox + number); Enable upload speed limit N KB/s (checkbox + number); Disable for local network servers (checkbox). [V] Session-level limits (Session > Speed Limits) override global and per-site limits. [V]

### 1.19 Transfer > Taskbar Caption

| Label | Default | Conf |
|---|---|---|
| Transfer | `FlashFXP %s %ttr %p %n` | [V] |
| FXP Transfer | `FlashFXP %ttr %te %n` | [V] |

Variables: `%f` file count, `%d` directory count, `%s` transfer speed, `%p` progress, `%n` file name, `%te` time elapsed, `%tr` time remaining, `%ttr` queue time remaining, `%site` site name, `%tsite` to-site name (FXP), `%fsite` from-site name (FXP). [V]

### 1.20 Interface

| Label | Type and choices | Default | Conf |
|---|---|---|---|
| Layout: Main | dropdown: Horizontal / Vertical | | [V] |
| Layout: Queue / Status | dropdown: Horizontal / Vertical | | [V] |
| Layout: Folder Tree | dropdown: Horizontal / Vertical | | [V] |
| Position: Queue / Status | dropdown: Top / Bottom | | [V] |
| Position: Transfer Graph | dropdown: Bottom / Under Status / Under Queue | | [V] |
| Display: List Icons | dropdown: Large Icons / Small Icons / List / Details | | [V] |
| Display: Break Menu at (lines) | number, 0 = no limit | 25 | [V] |
| Display: Speed format | dropdown: Auto / Kilobytes per second (KB/s) / Kilobits per second (kbps) | | [V] |
| Display: Size Format | dropdown: Auto / Kilobytes (KB) / bytes | | [V] |

### 1.21 Interface > Colors

Colour buttons (right-click resets to default): File Listing: Text, Background, Background (offline). Information Bar: Active, Normal. Status Window: Command, Left Server Reply, Right Server Reply, Error, info, Queue Completed, URL, Background. Transfer Progress bar: Existing Progress, New Progress, checkbox "Blend with window theme", button "Random picker". [V]

### 1.22 Interface > File Browser

| Label | Type and choices | Conf |
|---|---|---|
| File List Default Sort: Local | dropdown: Name / Size / Type / Date, plus A-Z / Z-A | [V] |
| File List Default Sort: Remote | dropdown: (Name) / Size / Date / Owner / Group / Attributes / File Extension, plus A-Z / Z-A | [V] |
| Auto size file list columns | checkbox | [V] |
| Auto size queue list columns | checkbox | [V] |
| Group folders on top | checkbox | [V] |
| Group symbolic link folders under regular folder | checkbox | [V] |
| Full row select | checkbox | [V] |
| Grid lines | checkbox | [V] |
| Folder Tree: Auto expand folders | checkbox | [V] |
| Folder Tree: Double click to change folder | checkbox | [V] |
| Local Browser: Generic shell icons | checkbox | [V] |
| Local Browser: Overlay icons | checkbox | [V] |
| Local Browser: Show Hidden Files, folders, or drives | checkbox (hidden items are also not transferred when off) | [V] |

### 1.23 Interface > Fonts

Font buttons: Application, File Listing, Status Window, Queue Window, Graph (right-click the sample resets). [V]

### 1.24 Interface > Graph

| Label | Type and choices | Conf |
|---|---|---|
| Clear graph on connect | checkbox | [V] |
| Monitor | dropdown: Continuously / Only during transfer / Only while connected | [V] |
| Scale Values | dropdown: None / Left / Right / Both | [V] |
| Disable hint window | checkbox | [V] |
| Grid Style | dropdown: None / Solid / Dotted | [V] |
| Type | dropdown: 3D / Solid / Line | [V] |
| Max Value | dropdown: Automatic / 33.6 kbps / 56 kbps / 64 kbps / 128 kbps / 256 kbps / 384 kbps / 512 kbps / 768 kbps / 1 mbps / 1.544 mbps / 3 mbps / 10 mbps / 44.736 mbps / 100 mbps / 1000 mbps / Custom value (+ KB/s number) | [V] |
| Colors | buttons: Transfer / Text / Grid / Border / Graph background / Background | [V] |

### 1.25 Interface > Toolbar

Background (dropdown of solid/gradient images, or a custom solid colour since 4.4); Stretch Background (checkbox); Main buttons (dropdown of image sets); Navigation buttons (dropdown of image sets). Theme packs are `.ffxptheme` zip files containing `toolbar.ini` (`[toolbar] name= main= nav= background= readme= license= info= url=`). [V]

### 1.26 Preferences items added in 5.x (from 5.x help and changelog)

| Label | Where | Type | Notes | Conf |
|---|---|---|---|---|
| Screen reader friendly taskbar caption | General > Options | checkbox | Caption becomes `<site name> - FlashFXP` | [V] |
| Use single color application icon | General > Options | checkbox | Icon otherwise changes with state: red offline, orange connecting, blue connected, green transferring. Added 5.1.0.3820 | [V] |
| Create a backup copy of file original file on upload | General > View and Edit File | checkbox | Remote edit: first edit of a file makes a timestamped backup. Added 5.1.0.3861; also exists per file association | [V] |

## 2. Site Manager (F4)

### 2.0 Structure

- Left: tree of sites and groups (folders, nestable). Selecting a group shows a transfer summary. Quick Connect entries are also listed and editable here. A search bar sits above the tree (5.4). Sites configured for an encrypted connection show a lock overlay icon (5.2). [V]
- Tab layout differs by version:
  - 4.x help: `General` | `FTP` (sub-tabs `Options`, `Transfer`, `Advanced`, `SSL`) or `SFTP` (sub-tabs `Options`, `Connections`, `Advanced`) | `Bookmarks` | `Statistics`. [V]
  - 5.1+ (changelog 5.1.0.3839: "site profile settings ... are now consistent across all connection types ... Each connection type now has its own tab"). The 5.x help table of contents lists the tabs as `General`, `Options`, `Connection`, `Transfer`, `FTP`, `SSL`, `SFTP`, `Bookmarks`, `Statistics`. [V] The 5.x help pages for the `Options`, `Connection`, `Transfer` and `SFTP` tabs are not archived and the live site refuses automated clients, so the assignment of each option to a 5.x tab in the tables below is taken from the 4.x page plus the 5.x `FTP` and `SSL` pages (which were read); rows marked `tab [?]` are placed by inference.
- Since the UI will be redesigned, what matters is the option set. Every per-site option found is listed below once.

### 2.1 General tab

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| Site Name | text | | Also the section name of the site in Sites.dat | [V] |
| Connection Type | dropdown: FTP / SFTP over SSH / FTP using Implicit SSL / FTP using Explicit SSL (AUTH SSL) / FTP using Explicit SSL (AUTH TLS) | FTP (registry `DefaultConnectionType` 0-4 can change it) | URL prefixes `ftp://`, `sftp://`, `ftps://` (implicit), `ftpes://` (both explicit kinds). AUTH SSL vs AUTH TLS selects the argument of the `AUTH` command | [V] |
| Protocol version (FTP+SSL) | dropdown: Auto / SSLv3 / TLSv1 / TLSv1.2 | Auto (registry `DefaultConnectionSubType` 0-3) | 4.x had only SSLv3 / TLSv1; TLSv1.2 added in 5.0.0.3771. "Auto" is named only in the registry value table | [V] |
| Protocol version (SFTP) | dropdown: Auto / 2 / 3 / 4 / 5 / 6 | Auto (registry `DefaultConnectionSubType` 0-5) | SFTP protocol version; "some SFTP security proxies require using v3" | [V] |
| Address | text + "Address" button | | Host name or IP. `host:port` and `[IPv6]:port` are parsed. The button opens the IP Address dialog (2.9) for multiple hosts | [V] |
| Port | number | 21 FTP, 22 SFTP, 990 implicit FTPS | | [V] |
| Login Type | dropdown: Anonymous / Normal / Prompt for password / Public Key / Public Key (Pageant) | | Anonymous = USER anonymous + PASS = e-mail from Preferences. Prompt can remember the password for the session. Public Key falls back to password if set. The 5.4 changelog calls the key type "Key based" | [V] |
| User Name | text | | Blank = prompt at login | [V] |
| Password | text (masked; reveal governed by Preferences) | | Blank = prompt at login | [V] |
| Private Key | dropdown of keys in Key Manager | | SFTP only | [V] |
| Client Certificate | dropdown of X.509 certs in Key Manager | | FTPS only (TLS client certificate auth) | [V] |
| Key Manager | button | | Opens Key Manager (section 9) | [V] |
| Remote Path | text | | CWD after login | [V] |
| Local Path | text | | Local pane changes to it before connecting | [V] |
| Proxy Server | dropdown: (global default) / none / any named proxy profile | | Per-site proxy override | [V] |
| Time Zone | dropdown incl. auto-detect ("Auto-Discovery") | auto | Server clock offset used to interpret LIST dates; auto-detect is most accurate when the server supports it (MDTM/MLSD-based detection is [M]) | [V] |
| Notes | multi-line text | | Free text, never sent | [V] |

### 2.2 Options (4.x: FTP > Options; 5.x: split between `Options` and `FTP` tabs)

| Label | Type and choices | Default | Protocol effect | 5.x tab | Conf |
|---|---|---|---|---|---|
| List command | dropdown: Auto Detect / List / MLSD / STAT-L | Auto Detect (MLSD used when FEAT advertises it) | `LIST` on data channel; `MLSD` (accurate dates, UTF-8, no parameters, symlinks look like plain folders, hidden files only if the server shows them); `STAT -l` on the control channel (no data connection; not all servers) | FTP | [V] |
| List parameters | dropdown: (Global) / Default / Show Hidden Files (-al) / Custom | (Global) | Only used with LIST | FTP | [V] |
| Data Connection mode | dropdown: Use global settings / Passive mode (PASV) / Active mode (PORT) | Use global settings | | FTP | [V] |
| Resume Support | dropdown: Auto detect / Yes / No | Auto detect | Whether REST is used | FTP | [V] |
| Character Encoding | dropdown: Use global settings / Auto / ANSI / UTF-8 (iso-8859-1/Latin 1) | Use global settings | Since 5.1.0.3817 Auto detects UTF-8 and converts non-UTF-8 text with the OS code page (before: CP1252). Since 5.0.0.3805 the setting also applies to MLSD listings | Options | [V] (tab [?]) |
| Strict character encoding | checkbox | off | "When checked, FlashFXP will not attempt to detect UTF-8 mixed with non-UTF-8 text" (fixes GBK/GB2312 on Xlight). Added 5.4.0.3970, "Site Manager / Options tab" | Options | [V] |
| Cache directories | checkbox | global | Per-site folder cache (session lifetime; cached folders show a green "+") | Options | [V] (tab [?]) |
| Use skiplist | checkbox | global | Applies global + per-site skip list | Options | [V] (tab [?]) |
| Activate synchronized browsing on connect | checkbox | | Requires Local Path and Remote Path to be the two roots of the same tree | Options | [V] (tab [?]) |
| Use site IP for passive mode connections | checkbox, 3 states: off / on / intermediate = auto-detect | | Ignore the IP in the 227 reply and connect the data socket to the control-connection host (NAT'd servers, bouncers) | FTP | [V] |
| Send anti-idle keep alive | checkbox | global | Per-site enable of Preferences > Keep Alives | Options | [V] (tab [?]) |
| Send NOOP during transfer (not recommended) | checkbox | global | | FTP | [V] |
| Use APPE to resume uploads | checkbox | global (off = REST + STOR) | | FTP | [V] |
| Site does not support FEAT command | checkbox | off | Never send FEAT; features depending on FEAT become unavailable | FTP | [V] |
| Force custom IP address in active mode | checkbox | global | Use the Preferences "Force active mode to use local IP" address in PORT | FTP | [V] |
| Compression (MODE Z): List / Upload / Download / FXP | 4 checkboxes | global | Per-site MODE Z | FTP | [V] |
| Account | text | | Sent with `ACCT` when the server asks (332) | FTP (group "Advanced") | [V] |

### 2.3 Transfer (4.x: FTP > Transfer; 5.x: `Transfer` tab)

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| File Transfer Rules: Custom Rules | button -> File Transfer Rules dialog | uses global | Per-site rules replace the global rules | [V] |
| File Transfer Rules: Custom Skiplist | button -> skip list editor | uses global | Per-site entries are used together with the global skip list | [V] |
| Speed Limits: Download / Upload | checkbox + KB/s each | unset | Per-site; session limit overrides | [V] |
| TCP/IP Buffer Size: Send | dropdown: (Global) / Auto / 4KB ... 1024KB | (Global) | | [V] |
| TCP/IP Buffer Size: Receive | dropdown: (Global) / Auto / 4KB ... 1024KB | (Global) | 5.1.0.3817 fixed send/receive being swapped on load: an importer must check which is which | [V] |
| File Name Conversion: Upload / Download / Site to Site | 3 dropdowns: Global / Don't convert / Lowercase / Uppercase / First letter uppercase | Global | | [V] |
| Site to site method | radio: Direct (FXP) / Indirect (protocol independent) | Direct | Indirect = download to a temp file, then upload, then delete temp (works for SFTP and mixed protocols) | [V] |
| Transfer From (RETR) Active Mode (PORT) | checkbox | off | As FXP source this site normally gets `PASV`; when checked it gets `PORT` | [V] |
| Transfer To (STOR) Passive Mode (PASV) | checkbox | off | As FXP target this site normally gets `PORT`; when checked it gets `PASV` | [V] |

### 2.4 Advanced / Connection (4.x: FTP > Advanced; 5.x: `Connection` tab, tab [?])

| Label | Type | Default | Notes | Conf |
|---|---|---|---|---|
| Retry Delay | number (seconds) | global | | [V] |
| Retry Count | number | global | | [V] |
| Bind Socket to IP | text/dropdown | global | Per-site local bind address | [V] |
| Ident User ID | text | global | Per-site ident reply (ident server must be enabled) | [V] |
| Copy URL - Mapping: HTTP URL | text | | e.g. `http://server.com`; enables "Copy to clipboard > HTTP" | [V] |
| Copy URL - Mapping: Server Web Root Path | text | | e.g. `/home/<user>/public_html/` | [V] |

### 2.5 SSL tab (FTP, FTPS)

| Label | Type | Default | Protocol effect | Conf |
|---|---|---|---|---|
| Secure file listing | checkbox | | `PBSZ 0` + `PROT P` for LIST/MLSD data connections, otherwise `PROT C` (command names are standard RFC 4217 behaviour, [M]; the option itself is [V]) | [V] |
| Secure File Transfers | checkbox | | `PROT P` for RETR/STOR data connections | [V] |
| Secure site to site transfers (not supported by all servers) | checkbox | | Encrypted FXP. The help does not name the commands; the changelog shows SSCN and CPSV are both used (section 5) | [V] |
| Turn off fingerprinting checking on data connection | checkbox | off | Disables the check that the data connection certificate matches the control connection's ("virtual FTP sites" need it) | [V] |
| After login use Clear Command Channel | checkbox | off | Sends `CCC` after login so NAT helpers can see PORT/PASV | [V] |
| Use Compression | checkbox | | TLS-level compression (5.x help only) | [V] |
| Ciphers | text | | Custom OpenSSL cipher string, changes cipher priority (5.x help only) | [V] |
| Server Certificate: View | button | | Shows the stored server certificate | [V] |
| Server Certificate: Reset | button | | Forgets the stored certificate; next connect prompts to accept and save again | [V] |

Certificate trust model: first connect prompts to accept and store the server certificate per site (trust on first use); signed certificates are verified through the Windows certificate store (Features page); a copy of the CA store is kept as `ca_root.pem`. Scheduled tasks auto-reject untrusted certificates and host keys. [V]

### 2.6 SFTP options (4.x: SFTP > Options / Connections / Advanced; 5.x: `SFTP` tab plus the common tabs)

| Label | Type and choices | Default | Notes | Conf |
|---|---|---|---|---|
| Cache directories | checkbox | global | | [V] |
| Use skiplist | checkbox | global | | [V] |
| Activate synchronized browsing on connect | checkbox | | | [V] |
| Send anti-idle keep alive | checkbox | global | | [V] |
| Enable Compression | checkbox | global | SSH zlib compression | [V] |
| Retry Delay / Retry Count | numbers | global | | [V] |
| Speed Limits: Download / Upload | checkbox + KB/s | unset | | [V] |
| Bind Socket to IP | text/dropdown | global | | [V] |
| TCP/IP Buffer Size: Send / Receive | dropdowns: (Global) / Auto / 4KB ... 1024KB | (Global) | | [V] |
| Copy URL - Mapping: HTTP URL / Server Web Root Path | text | | | [V] |
| Encryption | dropdown: Use global settings / Use custom settings | Use global settings | Custom = per-site ordered cipher/MAC check-lists | [V] |
| Custom SFTP server (exact label unknown) | text | | "Added: The ability to set a custom Sftp Server via the Site Manager > SFTP Tab" (5.1.0.3839): path of the sftp-server subsystem/binary to launch | [V] (label [?]) |

### 2.7 Bookmarks tab

List of bookmarks per site; each has Caption (text), Remote Path (text), Local Path (text + browse), and Synchronized Browsing (dropdown: Default / Enabled / Disabled, in the Add/Edit Folder Bookmark dialog). Bookmarks appear in the bookmark drop-down of the main window (Ctrl+B) and can be referenced in custom commands with `%b[caption]`. Stored in `bookmarks.dat`. [V]

### 2.8 Statistics tab

Selected Site: created time, last connected, total connections, uploads, downloads, FXP uploads, FXP downloads, total, with Reset. Totals (all sites): last reset, uploads, downloads, FXP total, total, with Reset. Stored in `Stats.dat`; INI `[main] NoStats=1` disables statistics entirely. [V]

### 2.9 IP Address dialog (multiple hosts per site, i.e. bouncer lists)

A list of `host` or `host:port` entries (IPv6 as `[addr]:port`). FlashFXP tries each in turn and stops at the first success or at the end of the list; reconnect attempts then follow the retry settings. When the list is used the Address field shows the entries read-only; selecting one of them in the field sets the starting position. [V]

### 2.10 Site tree right-click menu and other site operations

| Command | Notes | Conf |
|---|---|---|
| Connect | | [V] |
| New > Site / New > Group | Groups nest | [V] |
| Import | Import Sites dialog (Format dropdown, File, Group) | [V] |
| Export | Writes a site or a group to a `.ftp` file "in XML format"; importable by FlashFXP (`-import=` on the command line) and other clients. Can be disabled by registry `DisableExport` | [V] |
| Copy to Clipboard as URL | Prefix follows the connection type; asks before including user name and password (URL-encoded since 5.4.0.3950) | [V] |
| Copy to Site Manager (Ctrl+C) | Only for Quick Connect entries | [V] |
| Delete (Del) | Deleting a group deletes everything inside | [V] |
| Rename (F2) | Quick Connect entries cannot be renamed | [V] |
| Move to... | Move a site to another group | [V] |
| Copy | Duplicate with settings, stats and bookmarks | [V] |
| Disable Site (Ctrl+D) | Disabled sites are hidden from the connect drop-down menu | [V] |

Import formats: the help only says "sites from earlier versions of FlashFXP or another FTP client"; the Format dropdown contents are not documented. The 5.2.0.3905 changelog confirms a FileZilla importer ("Fixed issue importing sites from FileZilla with base64 encoded passwords"). Other formats: see section 10.6. [V] / [?]

### 2.11 Options asked for in the brief that are NOT separate documented Site Manager options

| Brief item | Finding | Conf |
|---|---|---|
| "use PRET" | No checkbox is documented in the 4.4 or 5.x help. See section 5/7 for what the changelog says | [?] |
| SSCN vs CPSV choice | No documented selector; a single checkbox "Secure site to site transfers" | [V] |
| SSL session reuse | No documented checkbox; the 5.1.0.3818 changelog mentions "SSL session re-use when using active mode (PORT/EPRT) data connections", so reuse is implemented and automatic | [V] |
| Custom commands on login | 5.x help (Custom Commands page): "You can configure each individual site profile to perform a series of commands after login". The control's label/tab is not in the pages read | [V] (label [?]) |
| "On transfer complete" per site | Not per site: global default (Preferences > Transfer), per session (Session menu), per schedule | [V] |
| Per-site sorting | Not documented; sorting defaults are global (Interface > File Browser) | [V] |
| Server type selector | None documented; listing format is auto-detected (SYST + parser) | [V] |
| Selective transfer per site | Not per site: per session, per scheduled task, per queue item | [V] |

## 4. Queue, transfer mode, filters and file-exist rules

(Section 3, Quick Connect, is further down; sections are written in priority order.)

### 4.1 Queue model

- The queue is a single ordered list processed top to bottom, one item at a time per FlashFXP instance. There is no documented "simultaneous transfers" setting; parallelism is obtained by opening more instances (Session > New Session, F12) and the changelog repeatedly mentions "multiple parallel copies of FlashFXP" downloading the same file set with mutex protection. [V]
- Item types (from the `.fqf` format): file, folder, action file, action folder, action other. Actions are enqueued delete / rename / move / raw command. [V]
- Queue columns named in the help: name, target, size, remark. [V]
- Direction values: `-->`, `<--`, Up Left, Down Left, Up Right, Down Right, and "failed" variants. [V]
- Failed items stay in the queue marked failed unless "Remove failed transfers from queue" is on. Retry counts are per transfer kind (Upload / Download / Site to Site), optional "Move to the bottom of queue before retrying", optional "Reset and retry failed transfers" before the completion action. [V]
- An enqueued delete of an item that is also queued for transfer is executed only after that transfer succeeded, regardless of queue order. If failed transfers are pending when a queued delete is reached they are reset and retried; if they fail again the whole queue is aborted (5.1.0.3817). [V]
- Folders in the queue are expanded lazily when reached; "Expand Folder" / "Expand All Folder" force it. A background worker pre-computes local folder sizes for the ETA (INI `DirSizeWorker`). [V]

### 4.2 Queue menu (main menu > Queue)

| Command | Notes | Conf |
|---|---|---|
| Transfer | Start the queue (Ctrl+Z) | [V] |
| Restore.. (F11) | Restore Queue dialog: list of saved queue files by date, filter Auto-Save / All, preview pane, Load / Delete / Delete All / Close | [V] |
| Load.. | Load a `.fqf` file | [V] |
| Save.. | Save queue to `.fqf`; the save dialog has a "Save Selection" file-type filter that saves only selected items | [V] |
| Schedule At.. | One-time schedule: "Start on" date+time; "On Transfer Complete" dropdown; "Stop Queue if not completed by" checkbox + date+time, then a further action. FlashFXP must stay open | [V] |
| Info | Counts of files, folders and (5.1+) commands in the queue | [V] |
| Clear | Remove everything (confirmation optional) | [V] |

### 4.3 Queue window right-click menu

| Command | Notes | Conf |
|---|---|---|
| Transfer (Ctrl+Z) | | [V] |
| Advanced > Open source folder / Open target folder / Open source & target folders | | [V] |
| Advanced > Expand Folder / Expand All Folder | | [V] |
| Edit | Edit Queue Item dialog, see 4.4 | [V] |
| Delete | Remove selected items | [V] |
| Move > Move up / Move down / Move to top / Move to bottom | | [V] |
| Failed > Reset Selected / Reset All Failed / Clear All Failed / Mark As Failed | | [V] |
| Schedule At.. / Info.. / Restore.. / Load.. / Save.. / Clear Queue | Same as Queue menu | [V] |

Toolbar: "Stop queue after current transfer" (Ctrl+P toggles stop-after-current / resume), "Abort", "Transfer queue", "Queue selected", "Transfer selected". [V]

### 4.4 Edit Queue Item dialog

| Item kind | Fields | Conf |
|---|---|---|
| File transfer | Options: "Selective Transfer rule set" (name of a rule set); "Synchronization" dropdown: One way (default) / One way with Delete (deletes target items not present on the source). Source and Target blocks each with Name, Path, "Site or Local" | [V] |
| Custom command | Command to be executed on the server | [V] |
| Delete | Folder or filename; for folders: "Include sub-folders" (checkbox, default on) and "File Mask (*.*)" (several masks separated by `;`) | [V] |
| Rename | From, To | [V] |

### 4.5 How items get queued

| Action | Shortcut | Conf |
|---|---|---|
| Transfer (queue + start) | Ctrl+T | [V] |
| Queue | Ctrl+Q | [V] |
| Transfer As / Queue As (rename target first) | Ctrl+Alt+T / Ctrl+Alt+Q (also Shift+Ctrl+T / Shift+Ctrl+Q) | [V] |
| Enqueue > Delete | Ctrl+Del | [V] |
| Enqueue > Rename | Ctrl+Alt+N | [V] |
| Enqueue > Move (remote only) | Ctrl+Alt+M | [V] |
| Enqueue > Raw Command (remote only) | Ctrl+Alt+R | [V] |
| Shift + Queue | Allows queuing the same items several times | [V] |
| Drag and drop | Action configurable (queue or transfer), see 1.3 | [V] |
| Manual Get (Ctrl+G) | Download by typed path when listing is disabled | [V] |
| Clipboard monitor | URLs copied to the clipboard are queued (and optionally transferred) | [V] |
| Custom command macros | `/queue selected`, `/enqueue ...` (5.x macros, see 6.6) | [V] |
| Raw command typed while busy | Is enqueued instead of executed (4.4) | [V] |

### 4.6 Transfer mode (ASCII / Binary / Auto)

Session > Transfer Mode and the toolbar button select ASCII / Binary / Auto for the session; Preferences > Transfer sets the startup default. Auto uses Filters > ASCII: a list of `.ext` entries or exact file names (e.g. `.html`, `index.html`); matches go ASCII, everything else binary. "Use smart mode handling" avoids redundant TYPE commands. There is no per-queue-item "transfer as ASCII/binary" field in the documented `.fqf` format or Edit Queue Item dialog. [V]

### 4.7 Filters dialog (Options > Filters..)

Tabs: ASCII, Skip List, Priority List, Highlights. [V]

Skip List tab:

| Label | Type and choices | Default | Conf |
|---|---|---|---|
| Entries (New / Delete / Edit) | each entry = Pattern + Compare | | [V] |
| Compare | dropdown: Name of File / Name of Folder / Path of File / Path of Folder / Any | | [V] |
| Enable skip list | checkbox | | [V] |
| Skip 0 byte files | checkbox | | [V] |
| Skip empty folders | checkbox | | [V] |
| Display skip items in (colour) | checkbox + colour dropdown | red | [V] |
| When to skip | dropdown: Automatic File Transfers / Manual File Transfers / Both | | [V] |

"Automatic" = items FlashFXP enqueues itself while expanding a queued folder; "Manual" = items the user queues directly. Per-site skip entries are added to the global list. Skipped transfers can be logged to `skip.log` with a reason. [V]

Priority List tab: ordered list of masks (New / Delete / Edit / Move Up / Move Down); matching files are transferred before the others, in list order (typical scene use: `*.sfv`, `*.nfo` first). [V] (the scene example is [M])

Highlights tab: ordered list of mask + colour (New / Delete / Edit / Move Up / Move Down), "Enabled" checkbox; the first 10 entries get shortcuts Alt+1 ... Alt+0. Stored in `Favorite.dat`. [V]

Pattern syntax for all masks: `*`, `?`, `[set]`, `[^set]`, ranges `a-z`, backslash escapes, case-insensitive. Since 5.0 a mask prefixed `rx:` is a PCRE regular expression (example `rx: .*(txt|log)$`). 5.x also has "mask modifiers" such as `:age+1d` and `:size` appended to a mask, and `-f` / `-d` (files / dirs) and `-F` / `-D` (same, excluding symbolic links) for the select macros; the dedicated help page for mask modifiers could not be fetched. [V] (modifier list incomplete [?])

### 4.8 Selective Transfer (Tools > Selective Transfer)

Named rule sets; `<default>` cannot be deleted. Each set has a File List and a Folder List, each a list of masks with one action for the list: Transfer or Skip. Evaluated when an item is about to be inserted into the queue. A set is chosen for the session (menu radio item), for a scheduled task, per queue item, or with `-ruleset="<name>"`. Buttons: Activate / Save / Cancel; shortcuts Ctrl+A / Ctrl+D / Ctrl+N (rule set add / delete / rename), Ctrl+1 / Ctrl+2 (file mask add / delete), Ctrl+3 / Ctrl+4 (folder mask add / delete). Warning from the help: an empty list with action Skip skips everything. [V]

### 4.9 File Transfer Rules (Options > File Transfer Rules..) = the file-exist table

This is NOT a fixed grid of download/upload/FXP columns by smaller/equal/larger rows (that was the FlashFXP 2.x/3.x "File Exist" page [M]). In 4.x/5.x it is an ordered list of rules; the first matching rule wins. Rules made unreachable by an earlier rule are shown struck-out in red. Controls: Add / Delete / Edit / Move Up / Move Down. [V]

Each rule has four fields:

| Field | Choices | Conf |
|---|---|---|
| Size (destination vs source) | No Compare / Smaller / Equal / Larger / Different | [V] |
| Date (destination vs source) | No Compare / Older / Equal / Newer / Different | [V] |
| Transfer | No Compare / Download / Upload / Site to Site | [V] |
| Action | Ask / Overwrite / Skip / Resume / Rename | [V] |

Action semantics: [V]
- Ask: "Confirm file replace" dialog (flashes the taskbar; plays the File Exists sound).
- Overwrite: replace.
- Skip: leave the destination alone.
- Resume: if destination is smaller, transfer only the remainder (REST, or APPE for uploads when enabled); if destination is bigger than the source the file is skipped.
- Rename: the existing destination file is renamed to `{name}_<yyyymmddhhmmss>{.ext}` (current timestamp) and the new file is then transferred under the original name. Note this renames the old file, not the incoming one.

Fallbacks and advanced settings:

| Label | Type and choices | Conf |
|---|---|---|
| On transfer error | dropdown: Ask / Overwrite / Skip / Resume / Rename / Use Rules (5.0.0.3779+) | [V] |
| If no rules match then | dropdown: Ask / Overwrite / Skip / Resume / Rename | [V] |
| When asked, wait specified number of seconds, then overwrite | checkbox + seconds | [V] |
| KB's to Rollback on resumed downloads | checkbox + number (KB) | [V] |
| Only resume files transferred in binary mode | checkbox | [V] |
| Request size/date prior to transfer | checkbox (sends SIZE / MDTM, or uses the listing, before each file so the rule sees fresh values) | [V] |
| Preserve file Date: Upload / Download / Site to Site | 3 checkboxes (server must allow setting the date; commands in section 7) | [V] |

Scope: global, per site (Site Manager > Transfer > Custom Rules), per scheduled task ("Use existing rules" / "Use custom rules"), and per invocation with the command-line switches `-ask`, `-overwrite`, `-skip`, `-resume`. [V]

Default rule set shipped with a fresh install: not documented in any source read. [?]

## 5. FXP (site to site) behaviour

### 5.1 User-facing switches

| Item | Where | Values | Conf |
|---|---|---|---|
| Site to site method | Site Manager > Transfer | Direct (FXP) / Indirect (protocol independent) | [V] |
| Transfer From (RETR) Active Mode (PORT) | Site Manager > Transfer | checkbox, off | [V] |
| Transfer To (STOR) Passive Mode (PASV) | Site Manager > Transfer | checkbox, off | [V] |
| Secure site to site transfers (not supported by all servers) | Site Manager > SSL | checkbox | [V] |
| MODE Z: FXP | Preferences > Transfer > FTP - MODE Z, and per site | checkbox; both servers must support MODE Z | [V] |
| Retry Failed Transfers: Site to Site N Times | Preferences > Transfer | checkbox + number (added 3.2) | [V] |
| Filename Case Conversion: Site to Site | Preferences > Transfer > Options, and per site | dropdown | [V] |
| Preserve file Date: Site to Site | File Transfer Rules > Advanced | checkbox | [V] |
| Logging: Site to Site | Preferences > General > Logging | checkbox | [V] |
| Taskbar caption "FXP Transfer" | Preferences > Transfer > Taskbar Caption | text with `%tsite` / `%fsite` | [V] |
| `FtpNatTrick` | flashfxp.ini `[main]` | 0/1, default 0. "experimental feature ... to try and trick NAT routers/firewalls into allowing site to site transfers" | [V] |
| `-fxp <source>;<destination> -remotepath=... -remotepath=...` | command line | Site Manager names only | [V] |

### 5.2 Which side gets PASV and which gets PORT

- Default direction (derived from the two checkbox descriptions): the SOURCE site (RETR side) is sent `PASV`; the 227 reply's address is sent to the TARGET site (STOR side) as `PORT`. [V]
- "Transfer From (RETR) Active Mode (PORT)" on the source site inverts its role (source gets PORT, so the target must be passive). "Transfer To (STOR) Passive Mode (PASV)" on the target site makes the target passive (source then gets PORT). Both checkboxes express the same inversion from each side's point of view, per site. [V]
- Alternate FXP method: the 1.2 changelog describes automatic switching "between normal and alternative FXP" when a transfer errors (and a fixed loop when both sites error), plus "more error handling to deal with failed PASV during FXP". So the client automatically retries with the roles swapped; there is no documented global "alternate FXP method" checkbox in 4.x/5.x beyond the two per-site checkboxes. [V] for the existence of the automatic fallback, [?] for its exact trigger conditions in 5.4.
- NAT handling: "Improved IP-NAT detection and handling when performing site to site transfers" (3.0.2); "Use site IP for passive mode connections" (tri-state) decides whether the IP from PASV is replaced by the site's connect address. [V] How the tri-state interacts with FXP (the address given to the other server) is not documented. [?]
- IPv6 FXP (EPSV/EPRT between servers): not documented. [?]

### 5.3 Secure FXP

- 2.1: "Added ssl fxp (glftpd & ioftpd compatible)". 3.0: "Added support for Secure FXP using SSCN". 4.2.2: "Improved automatic SSCN command switching and error handling when performing secure site to site transfers". 3.2: "The lock icon is now shown for SSL/TLS site to site transfers". [V]
- Mechanism (SSCN, as implemented by glftpd/ioFTPD/drftpd): both servers get `PROT P`; one of the two is sent `SSCN ON` so that it acts as the TLS client on the data connection while the other acts as TLS server; "automatic SSCN command switching" means FlashFXP decides which side receives `SSCN ON` / `SSCN OFF` and flips it on failure. The exact rule (which side first) is not documented. [V] that SSCN is used and switched automatically, [M] for the wire details.
- CPSV (the alternative used by e.g. RaidenFTPD/ioFTPD: `CPSV` replaces `PASV` and makes that server the TLS client): no mention anywhere in the help or in the complete changelog (1.x-5.4). Whether FlashFXP falls back to CPSV is unverified. [?]
- Fallback when a server refuses protection: "Auto fallback on PROT P or PROT C failure with error 534 as defined in RFC 2228" (3.2). Whether a failed secure FXP silently falls back to clear FXP or fails the item is not documented. [?]
- drftpd: the data connection goes to a slave with a different TLS session/certificate; the option "Turn off fingerprinting checking on data connection" and the 4.4.2 changelog note about "servers such as drftpd where the data connection was established with a slave server" apply. [V]

### 5.4 PRET

- 3.0: "Added PRET support". 3.6: "Improved PRET support (drftpd) when handling a server offline error message". [V]
- No user option is documented; PRET appears to be sent automatically when FEAT advertises it. Order on the wire for drftpd is `PRET RETR <file>` / `PRET STOR <file>` / `PRET LIST` before `PASV`. [M]
- For FXP the PRET is needed on whichever side receives PASV (so that a drftpd master can pick the slave). [M]

### 5.5 Pre-transfer checks, abort and errors

| Behaviour | Source | Conf |
|---|---|---|
| A hidden `SIZE <file>` is sent to the target before an FXP transfer so the file-exist rule has the target size (3.0.2) | changelog | [V] |
| With "Request size/date prior to transfer" on, the source is checked for existence before an FXP transfer (4.2.5) | changelog | [V] |
| FXP abort reworked in 4.3.0, "tested with pure-ftpd, gene6 ftp, proftpd, glftpd, ioftpd, vsftpd, drftpd, and serv-u"; "aborting a site to site transfer isn't very reliable. On *nix servers it often fails" | changelog | [V] |
| Handling of "550 Active transfer in process, terminate transfer with ABOR before proceeding." (3.0.2) | changelog | [V] |
| If the connection drops while waiting for the PORT reply, the queue stops with "server error, aborted" only on the first attempt (5.0.0.3795); later attempts retry | changelog | [V] |
| Transfer errors on either side during FXP trigger an abort of the other side (3.0.2 fix) | changelog | [V] |
| During FXP the speed is estimated by the client ("calculating" is shown until known) | changelog 4.0 | [V] |
| Stalled-transfer detection ("Restart transfer if no data is transferred for N seconds") cannot observe FXP data; how FlashFXP measures FXP progress (periodic `STAT`/`SIZE` polling?) is not documented | | [?] |
| "FXP not allowed" replies (e.g. 500/501/504 "Illegal PORT command", glftpd "Site-to-site transfers not allowed") are treated as transfer errors and go through the role-swap fallback, then the retry counter | inferred from 5.2 | [M] |
| XDUPE: "Added support for glftpd XDUPE. only modes 2-3 are supported" (1.4): on a dupe-rejected STOR the server lists existing file names in 553 `X-DUPE:` lines and the client removes those files from the queue | changelog; removal behaviour [M] | [V] |
| Date preservation after FXP uses the same "Preserve file Date" mechanism, executed as a separate step after the transfer (4.3.0), with several fixes for wrong times in FXP | changelog | [V] |

### 5.6 Indirect site to site

Download to a temp folder (`/set app.temp.folder.fxp "<path>"` overrides it), verify the download is complete, upload, delete the temp file. Works across protocols (FTP <-> SFTP) and when servers refuse foreign addresses. Reworked in 5.0 for broken connections; 5.2 added the completeness check. [V]

### 5.7 Server-side enabling documented in the help

ProFTPD: `AllowForeignAddress on` (and optionally `PassivePorts 49152 65534`). wu-ftpd: `port-allow` / `pasv-allow` classes in `/etc/ftpaccess`. MS IIS 5: registry `HKLM\SYSTEM\CurrentControlSet\Services\MSFTPSVC\Parameters\EnablePortAttack=1`. [V]

### 5.8 Simultaneous transfers

One transfer at a time per instance (control connection is busy during FXP). Multiple instances (F12) are the supported way to run transfers in parallel; `-id="<name>" -single -queue="<file>"` (5.x) lets a script append a queue to a named running instance. [V] No multi-connection or segmented transfer feature is documented. [V]

## 10. Config files, formats, encryption, and import (confirmed requirement)

### 10.1 Data files and their locations

Default location: `%APPDATA%\FlashFXP\<major>\` (e.g. `%APPDATA%\FlashFXP\5\`). The install also records paths in the registry (`HKLM\SOFTWARE\FlashFXP\<major>`, 64-bit under `Wow6432Node`); the value `InstallerDataPath` points at the data folder, and each data file can be redirected with a `REG_SZ` value named after the file (env vars like `%APPDATA%`, `%ALLUSERSPROFILE%` allowed). `-datafolder="<path>"` overrides at launch. Portable/U3 editions keep everything beside the exe and ignore the registry. [V]

| File | Format | Contents | Conf |
|---|---|---|---|
| `FlashFXP.ini` | INI (text, or encrypted when APP is on) | all application preferences | [V] |
| `Sites.dat` | INI (text, passwords obfuscated; whole file encrypted when APP is on) | Site Manager site profiles | [V] |
| `Quick.dat` | INI | Quick Connect profiles | [V] |
| `Stats.dat` | INI | per-site statistics (connection count, bytes, etc.) | [V] |
| `cert.dat` | binary | X.509 certs (FTPS) and RSA/DSA keys (SFTP) | [V] |
| `bookmarks.dat` | INI | folder bookmarks per site | [V] |
| `active_edits.dat` | (data) | history of remote-edited files (5.x) | [V] |
| `cmdv2.dat` | (data) | user custom commands | [V] |
| `Favorite.dat` | INI | highlight masks + colours (Filters > Highlights) | [V] |
| `Skiplist.dat` | INI | global skip list | [V] |
| `schedule.dat` | (data) | scheduled-task entries | [V] |
| `flashfxp.key` | text | product license key | [V] |
| `ca_root.pem` | PEM | copy of the system/user CA store (5.x) | [V] |

Older names seen in the changelog: custom commands were `commands.dat` style before `cmdv2.dat` (hence the "v2"); `BackupDAT=1` enables auto-backup of the data files (added 2.0). [V]

### 10.2 Transient / other files

- `.fqf` transfer queue files (section 4.9 / format in 10.4). Auto-saved queues live in the data folder and are listed by the Restore Queue dialog.
- `.fbk` backup files (Tools > Backup / Restore Configuration, or `-backup=`): a single file bundling all data files and (since 5.3.0.3925) scheduled tasks and their queue files. When an APP password is set and forgotten, after 3 failed attempts FlashFXP backs up the encrypted data files to an `.fbk` before resetting (4.4.2). [V]
- `.ftp` exported site/group files: XML, used by Site Manager Export/Import and `-import=`. [V]
- `.ulf` / `.dlf` language files (user / master); merged at runtime (5.2). [V]
- `.ffxptheme` toolbar theme zip (section 1.25). [V]
- Logs: `session.log`, `transfer.log`, `fail.log`, `skip.log`, `summary.log` (section 1.6). [V]

### 10.3 Sites.dat / Quick.dat structure and password obfuscation (important for import)

- The file is an INI. Each site is one section; the section name is the site's display name (group membership is encoded in the name with special separator characters — see the `.fqf` note). Known keys per section (from the Metasploit module, which parses the file as a plain INI): `IP` (host), `port`, `user`, `pass`, plus other fields (remote path, flags, SSL/encoding options) whose exact key names are not documented in any source read. [V] for IP/port/user/pass, [?] for the rest of the key names.
- Password field `pass` is a hex string. Decoding (verified from the open-source Metasploit post module `post/windows/gather/credentials/flashfxp.rb`, and corroborated by the 2011 Full-Disclosure post): XOR with the repeating magic key `yA36zA48dEhfrvghGRg57h5UlDv3`, with a running byte-difference chain. Reference implementation (Ruby, author theLightCosine):

```ruby
def decrypt(pwd)
  key = 'yA36zA48dEhfrvghGRg57h5UlDv3'
  pass = ''
  cipher = [pwd].pack('H*')          # hex string -> bytes
  (0..cipher.length - 2).each do |index|
    xored = cipher[index + 1].ord ^ key[index].ord
    xored += 255 if (xored - cipher[index].ord) < 0
    pass << (xored - cipher[index].ord).chr
  end
  pass
end
```

  This is the long-standing "trivially reversible" scheme (same magic key across all installs). It is NOT a secret; any importer can reproduce it. The 2011 disclosure notes "some variations to this process as implemented by fxppwd", so edge cases (very short passwords, trailing bytes) should be tested against real files. [V]
- This weak scheme is the default. When **Application Password Protection** is on, the whole `Sites.dat`/`FlashFXP.ini` is encrypted with a strong symmetric block cipher keyed by a 320-bit hash of the user password (the password is not stored), and the plain-INI parse fails (the Metasploit module prints "may be encrypted using external password"). An importer cannot read those files without the user's APP password; the import path must detect this (INI parse yields nothing / file has no `[` section headers) and ask the user to disable APP in FlashFXP first, or supply the password and reproduce the KDF+cipher (algorithm/cipher name not documented — likely Blowfish/Rijndael via the era's library, [?]). [V] for the existence and behaviour, [?] for the exact cipher.
- INI save behaviour: by default FlashFXP writes changes to disk immediately and watches the file for changes from other instances; `SaveOnExit=1` defers writing until exit and disables cross-instance detection. An importer that writes these files while FlashFXP is running can conflict. [V]

### 10.4 Queue file format (.fqf)

Lines separated by CR/LF; fields within a line separated by `0x01` (ASCII 1). Fields: Type, Direction, Source Host, Target Host, Source Filename (full path), Target Filename (full path), File Size. [V]

- Type: `0`=file, `1`=folder, `2`=action file, `3`=action folder, `4`=action other. [V]
- Direction: `0`=-->, `1`=<--, `2`=Up Left, `3`=Down Left, `4`=Up Right, `5`=Down Right, `10+`=failed. [V]
- Host field: the local side is `-` (ASCII 45). A site name is prefixed with `0x02` (ASCII 2). Queue files written by FlashFXP begin with `0x03` (ASCII 3) followed by an 8-hex-char 32-bit hash and then the site name. The site name matches the section name in Sites.dat (so sites in groups carry the group separators). [V]

### 10.5 INI-only / power-user settings (flashfxp.ini)

`[main]` section:

| Key | Values / default | Effect | Conf |
|---|---|---|---|
| `encrypt` | 0 (default) / 1 | encrypt FlashFXP.ini when APP is activated | [V] |
| `ANSI` | 0 / 1 (default) | ANSI control codes in status window | [V] |
| `HPC` | 0 (default) / 1 | high thread priority class | [V] |
| `SaveOnExit` | 0 (default) / 1 | defer saving options until exit | [V] |
| `NoStats` | 0 (default) / 1 | disable site statistics | [V] |
| `security` | 0 / 1 (default) | APP available in the GUI | [V] |
| `TmpVEPath` | path | temp folder for view/edit (`TmpVEPath` old name; 5.x `/set app.temp.folder.ve`) | [V] |
| `Zlib_Level` | 1-9 | MODE Z upload compression level | [V] |
| `DiskBuffer` | 32-2048 KB (default 256) | download disk write buffer | [V] |
| `file_mem_cache` | 2-50 MB (default 2) | in-memory directory cache size | [V] |
| `FtpNatTrick` | 0 (default) / 1 | experimental NAT trick for FXP | [V] |
| `DirSizeWorker` | 0 / 1 (default) | pre-calculate local folder sizes for ETA | [V] |
| `CacheFolder` | path | location of dir cache + temp files | [V] |
| `BackupDAT` | 0 / 1 | auto-backup data files (added 2.0) | [V] |
| `CDiT` | 0 (default) / 1 | include folder sizes in selection-size total (added mid-2003) | [V] |
| `[proxy] SKAI` | seconds (default 45) | NOOP-during-transfer keep-alive interval | [V] |
| `[run] app` / `param` / `show` | exe path / params (`%f`) / 0-1 | run a program after a successful transfer | [V] |

5.x exposes many more as `/set <key> <value>` raw commands (section 6.6); e.g. `app.closetotray`, `app.icon.static`, `app.os.theme`, `app.queue.parent`, `app.statusbar.idle.counter`, `app.browser.delete.recycle`, `app.browser.format.date/time`, `app.temp.folder[.fxp|.ve]`, `app.openssl <1.1.0|1.0.2>`, `app.info.bar.color.normal/active`, `app.toolbar.bg.color/img`. `[remembered]` ones persist in FlashFXP.ini; `[temporary]` ones last the session. [V]

Administrative lock-down (registry `HKLM\SOFTWARE\FlashFXP\<major>`, DWORD, decimal): `DisableAppSecurity`, `DisableBackup`, `DisableExport`, `DisableHistory`, `DisableLiveUpdate`, `DisableRevealPass`, `RequireSecureConnection`, `DefaultConnectionType` (0-4), `DefaultConnectionSubType` (0-5). [V]

### 10.6 Import from other clients / existing parsers

- FlashFXP's own Import Sites dialog (`Format` dropdown) imports "earlier versions of FlashFXP or another FTP client". Documented specifics from the changelog: WS_FTP v5.0 (1.x), FlashFXP v1.2 sites (1.x), FileZilla with base64 passwords (5.2). The complete dropdown list is not in any source read (likely also CuteFTP, WS_FTP, BulletProof, LeapFTP, FTP Voyager, SmartFTP, etc., but unverified). [V] / [?]
- FlashFXP exports its own sites as `.ftp` XML, which is the cleanest interop path both ways. [V]
- Other clients importing FROM FlashFXP: SmartFTP has a built-in FlashFXP (Sites.dat) importer (vendor KB 2756). FileZilla has no importer (feature request #2595, closed). WinSCP / FTPRush not confirmed. [V] / [?]
- Open-source reference code that reads Sites.dat and reverses the password scheme: Metasploit `post/windows/gather/credentials/flashfxp.rb` (parses the INI, keys `IP`/`port`/`user`/`pass`, `decrypt()` above); older `fxppwd` / "FlashFXP Password Decryptor" tools and the 2003 BID 7499 / EDB-22564 C program. These only recover credentials from the default (non-APP) obfuscation. [V]

### 10.7 Command-line parameters (full)

`FLASHFXP.EXE [-switches] [ftp://… | sitename | queuefile.fqf] [; second site]`. Site names use `\group\site`; values with spaces must be quoted. All settings are session-only. [V]

Switches (4.4 + 5.x): `-backup="<file.fbk>"`, `-datafolder="<path>"`, `-get` / `-go`, `-download`, `-upload`, `-fxp`, `-delete="<path>"`, `-raw="<cmd>"`, `-rawpre="<cmd>"` (5.x, inserts at top of queue), `-rawpost="<cmd>"` (5.x, appends), `-rename="<path>" -to="<path>"`, `-move="<path>" -to="<path>"`, `-max`, `-min`, `-tray`, `-lock[="<pwd>"]`, `-pass="<pwd>"`, `-savequeue[="<file>"]`, `-restorequeue`, `-queue="<file>"` (5.x), `-localpath="<path>"`, `-remotepath="<path>"` (twice for FXP), `-logpath="<path>"`, `-logopt=00000000` (8 flags: session, uploads, downloads, fxp, successful, failed, skipped, summary), `-logfile="<path>"` (3.0), `-ruleset="<name>"`, `-quit`, `-c<0-9>` (on-complete action), `-import="<file>" [-group="<g>"] [-yes] [-quit]`, `-overwrite` / `-ask` / `-skip` / `-resume` (5.0, override transfer rules), `-id="<name>"` / `-single` (5.x, single-instance tagging). [V]

### 10.8 Silent / installer switches

Documented in "Silent Installation / Installer Switches" (page not fetched this session); the installer is InstallAware (X4 since 5.4.0.3935). Install maintenance mode can relocate the data folder after install (4.4). [V] for existence, [?] for the exact switch list.

## 8. Proxy / firewall types

Global proxy profiles (Preferences > Connection > Proxy) or per site (Site Manager > General > Proxy Server). Each profile: Name, Type, Host, User, Port (usually 21 or 1080 for SOCKS), Password, Prompt (checkbox: ask for the password at connect). One profile can be "Make Default". [V]

Types (numbering from the 5.x help; the login scripts show the exact command sequence sent): [V]

| # | Type | Login sequence sent | Conf |
|---|---|---|---|
| 0 | None | — | [V] |
| 1 | Socks 4 | SOCKS4 binary | [V] |
| 2 | Socks 4a | SOCKS4a binary (hostname) | [V] |
| 3 | Socks 5 | SOCKS5 binary (user/pass auth supported) | [V] |
| 4 | HTTP Proxy | HTTP CONNECT (digest auth added 5.1.0.3828) | [V] |
| 5 | CheckPoint Firewall 1 | `USER <ftp-user>@<proxy-user>@<ftp-host>` / `PASS <ftp-pass>@<proxy-pass>` | [V] |
| 6 | OPEN ftp-host:ftp-port | `OPEN <host>:<port>` / `USER <user>` / `PASS <pass>` | [V] |
| 7 | SITE ftp-host ftp-port | `SITE <host> <port>` / `USER` / `PASS` | [V] |
| 8 | SITE ftp-host:ftp-port | `SITE <host>:<port>` / `USER` / `PASS` | [V] |
| 9 | SITE ftp-user@ftp-host ftp-port | `SITE <user>@<host> <port>` / `PASS` | [V] |
| 10 | SITE ftp-user@ftp-host:ftp-port | `SITE <user>@<host>:<port>` / `PASS` | [V] |
| 11 | USER ftp-user@ftp-host ftp-port | `USER <user>@<host> <port>` / `PASS` | [V] |
| 12 | USER ftp-user@ftp-host:ftp-port | `USER <user>@<host>:<port>` / `PASS` | [V] |
| 13 | USER ftp-user@ftp-host proxy-user | `USER <user>@<host> <proxy-user>` / `PASS` | [V] |
| 14 | USER proxy-user@ftp-host | `USER <proxy-user>@<host>` / `PASS` | [V] |
| 15 | Novell Border Manager FTP Proxy (5.x only) | `USER <proxy-user>@<ftp-user>@<host>` / `PASS <proxy-pass>@<ftp-pass>` | [V] |

Notes: 4.x labelled type 5 "CheckPoint Firewall 1" without showing the script and did not have type 15. There is no custom/scriptable proxy type beyond these fixed templates. A separate HTTP proxy (direct/auto-detect/manual) exists just for the Live Update check (1.5). SOCKS5 + active mode over a hostname and SOCKS5 regressions were fixed repeatedly (4.3, 4.4). [V]

## 9. SFTP specifics

- Connection type "SFTP over SSH", default port 22. Protocol version selectable Auto / 2 / 3 / 4 / 5 / 6. Library: SecureBlackBox (SFTP/SSH, X.509, keys); OpenSSL only for FTPS. [V]
- Authentication: Login Type = Normal (password), Prompt for password, Public Key, or Public Key (Pageant). Public key falls back to password if the key fails. With public key auth FlashFXP skips keyboard-interactive password prompts (4.2.0). Keyboard-interactive auth is otherwise supported (bug fixes 5.1.0.3817). Private key chosen from Key Manager (General tab). [V]
- Host key cache: SSH host keys are trusted on first use and stored; a 5.x raw command `/dialog ssh_host_keys` opens a dialog to view and delete cached host keys (5.2.0.3883). Scheduled tasks auto-reject untrusted host keys. [V]
- Ciphers / MACs / KEX: Preferences > Connection > SFTP Encryption has two ordered check-lists (Ciphers, MACs); only checked entries are offered, in order. Per site: Advanced > Encryption = Use global / Use custom. Full algorithm lists (help page "SFTP ciphers"): [V]
  - Ciphers: chacha20-poly1305@openssh.com, chacha20-poly1305, aes256-gcm@openssh.com, aes128-gcm@openssh.com, aes256-gcm, aes128-gcm, aes256-ctr, aes256-cbc, aes192-ctr, aes192-cbc, aes128-ctr, aes128-cbc, 3des-ctr, 3des-cbc, blowfish-ctr, blowfish-cbc, cast128-ctr, cast128-cbc, and (off by default) des-cbc, serpent*/twofish*/arcfour*/idea*/none.
  - MACs: chacha20-poly1305, aes128-gcm, aes256-gcm, hmac-sha1, hmac-md5, hmac-ripemd160(+@openssh.com), hmac-sha1-96, hmac-md5-96, hmac-ripemd, hmac-sha256@ssh.com, hmac-sha256-96@ssh.com, umac-32/64/96/128@openssh.com, hmac-sha2-256, hmac-sha2-512, none(off).
  - KEX: diffie-hellman-group-exchange-sha1/sha256, diffie-hellman-group1-sha1, diffie-hellman-group14-sha1, rsa1024-sha1, rsa2048-sha256, ecdh-sha2-nistp256/384/521 and other nist curves, ecdh-sha2-curve25519, curve25519-sha256@libssh.org (5.2).
  - Default cipher order change 5.4.0.3950: AES-GCM prioritised over chacha20-poly1305.
- Compression: SSH zlib, global or per site (Enable Compression), optional "Disable for local network transfers". [V]
- Keys: Key Manager generates RSA (768-8192, default 2048) and DSA keys and ECDSA (5.2); imports OpenSSH SSH-2, PuTTY SSH2, IETF SECSH, x509, PGP; exports PuTTY / OpenSSH SSH-2 / ssh.com SSH-2. [V]
- Can send shell commands over SSH when connected to an SFTP server (5.0). Custom SFTP server/subsystem path can be set per site (5.1). [V]

## 6. Menus, commands and tools

### 6.1 Main menu tree

Session, Sites, Options, Queue, Commands, Tools, Directory, View, Help. [V]

- **Session**: Quick Connect (F8); Save Path (> Local Path, Remote Path); Speed Limits (Download / Upload, session override); Transfer Mode (ASCII / Binary / Auto); On Transfer Complete (Idle / Disconnect Site(s) / Quit FlashFXP / Hang up / Hang up then quit / Hang up then turn off / Turn off computer / Log off computer / Hibernate / Sleep; + Show confirmation; + Reset and retry failed transfers); Minimize to System Tray (F9); New Session (F12); Exit (Alt+X). [V]
- **Sites**: Site Manager (F4); Key Manager; Security (Set / Clear / Change Password); Add Current Site; Import Sites; plus the saved-site list and connection history. [V]
- **Options**: Preferences (F6); File Transfer Rules; Filters; File Associations; Language (Translate / Import Language file / Download-Update). [V]
- **Queue**: see section 4.2. [V]
- **Commands**: Custom Commands (user-defined, listed here); Edit Commands (F7); Raw Command (Ctrl+R, with "Results in an edit window" checkbox). Custom commands are FTP-only. [V]
- **Tools**: Manual Get (Ctrl+G); Compare Folder Content (Compare Folders Ctrl+D, with options below); Text Editor; Schedule; Server File Search; Calculate Server Space Used; Selective Transfer (Edit + rule-set list); Clipboard (Monitoring / Auto Transfer); Marked List (Mark/Unmark spacebar, Select Marked, Clear, Import/Export clipboard); Backup / Restore Configuration. [V]
- **Directory**: Find; Find Next; Mask Select; Invert Selection; View Raw Directory; Copy Directory to Clipboard; Synchronized Browsing; Clear Folder Cache. [V]
- **View**: Left Folder Tree; Right Folder Tree; Status Window; Queue Window; Raw Command Line; Graph; Active Edits; Swap Panes; Single Connection Layout. [V]
- **Help**: Contents (F1); On-line Services (Home Page, Tutorial, Support, Customer Portal, Privacy Policy, Report a bug, Purchase); Check for New Version; About. [V]

### 6.2 Compare Folder Content options

Case-Sensitive; Partial Name Matching (treats `_`, space, `.` as equal, always case-insensitive); Compare Size; Compare Date; Don't Size Compare ASCII Files; Exclude File Extensions; Select Non-Matches; Hide Matching Files/Folders. [V]

### 6.3 File/tree pane context menus (remote)

Transfer (Ctrl+T); Queue (Ctrl+Q); Advanced Transfer (Transfer As, Queue As); Enqueue (Delete Ctrl+Del, Rename Ctrl+Alt+N, Move Ctrl+Alt+M, Raw Command Ctrl+Alt+R); View (Ctrl+V); Edit (Ctrl+E); Move (Ctrl+M); Delete; Rename (F2); Copy to clipboard (HTTP / URL / URL with Password / Name / Path+Name); Attributes (CHMOD) (Ctrl+O); Commands (custom); Sort By; Make Folder (Insert); New File; Copy Folder Name (Ctrl+Y, when connected to two sites); Refresh (F5). Local pane adds Explorer Menu (Shift/Ctrl+right-click), Open (Ctrl+O), Properties, and local `/copy /cut /paste`. [V]

### 6.4 CHMOD dialog

Owner/Group/Other read/write/execute checkboxes, Set UID, Set GID, Sticky bit, and a Permissions text field that accepts a numeric value, two values `folders,files` (e.g. `644,755`), and `-1` to keep existing (`-1,755`). Sends `SITE CHMOD`. [V]

### 6.5 Status window context menu

Error/Transfer Window toggle; Timestamp; Identification Tags ([R]/[L] prefix per side); Copy to Clipboard; Save to File; Clear. [V]

### 6.6 Custom commands and variables

Edit Commands (F7): each command has a Command string and an optional Shortcut Key (modifiers CTRL, ALT, CTRL+ALT, CTRL+SHIFT, ALT+SHIFT, CTRL+SHIFT+ALT + a character). Commands appear under the Commands menu and in pane context menus. A site profile can run a series of commands after login. Commands can be enqueued. Downloadable command sets exist for ioFTPD, GuildFTPd, glFTPD, RaidenFTPD. [V]

Command tokens (4.x set, all [V]): `%f` selected item name (file or folder); `%o` selected owner; `%g` selected group; `%p` current path; `%c` clipboard content; `%d[caption]` / `%d["caption"]` prompt for text; `%[number]` value of the Nth `%d` prompt; `%b[caption]` bookmark caption -> bookmark path. 5.x adds `%n` name without extension and `%e` extension (5.1.0.3850). A fuller 5.x token/modifier reference exists ("Command Tokens", "Token Modifiers", "Mask Modifiers", "Date Time Tokens", "Date-Time Format Strings") but those help pages are 404 in the archive and 403 live, so the complete 5.x token list is unverified. [V]/[?]

Scripted commands (4.x, [V]): `Delay [seconds]`; `List <params>`; `Compare`; `&window <title>` (text results window); `&list <params>`; `&cd <path>`; `&switch` (switch sides); `{ .. }` command group for paired commands (RNFR/RNTO); string functions `$lowercase()`, `$uppercase()`, `$uplowcase()`, `$replace("str","sub","new"[,1])`. Example: `{ RNFR %f / RNTO $lowercase(%f) }`; `SITE MSG %d[Please enter a message]`.

5.x macro/script engine (from changelogs, prefixed `/`): `/set <key> <value>` (section 10.5), `/select /andselect /selectall /deselect` (with mask modifiers, `-f/-d/-F/-D`), `/queue selected`, `/enqueue`, `/ren`, `/edit "<f>"`, `/view "<f>"`, `/copyfile "<src>" "<dst>"` (experimental, local or remote), `/crc32 /md5 /sha1` (hash macros), `/loadstr` (load rule set), `/writeln`, `/echo`, `/shell "<cmd>"` (shell over SSH), `/busybox` (busy dialog + cancel), `/confirm`, `/dialog <name>` (open a built-in dialog, bindable to a shortcut; e.g. `ssh_host_keys`), PCRE via `rx:` and inline `(...)` hash/path modifiers. The 5.x engine executes command blocks/includes in order (5.1.0.3817 overhaul). The full documented list is on the unreachable "Custom Commands > Commands" page. [V] for each named macro, [?] for completeness and exact syntax.

### 6.7 Tools detail

- **Server File Search**: Name (pattern), Look in (path), Server; Date tab (all / between dates / previous N months / previous N days); Advanced tab (Type All/Files/Folders, Size at-least/at-most KB, Search Depth 0=unlimited, Do not follow folder links). Results support Queue/Transfer and Set File Date/Time. [V]
- **Calculate Server Space Used**: Start In path or selected folders; List directories recursively (if supported); Do not follow folder links; Search Depth (0=unlimited); Check / Details (per-dir path, file count, nested folders, size). [V]
- **Schedule** (Windows Task Scheduler backed): Task Properties tabs General (queue file, selective transfer rule set, file transfer rules existing/custom), Schedule, Windows, Logging, Email (+ Mail Server Setup, with its own proxy). Scheduled tasks auto-reject untrusted certs/host keys and can create a desktop shortcut (5.4). [V]
- **Text Editor**: simple internal notepad-like editor (no UNIX/UTF-8 in the legacy internal editor). [V]
- **Backup / Restore Configuration**: single `.fbk`; restore can optionally recreate scheduled tasks in Windows Task Scheduler (5.3). [V]
- **Clipboard monitor / Marked List / Synchronized browsing / Folder cache**: sections 1.3, 6.1, and Directory menu. [V]
- Dupe/XDUPE handling: glftpd XDUPE modes 2-3 (section 5.5); no separate GUI tool. [V]

## 3. Quick Connect (F8)

Fields: History dropdown (last N connections, default 50; entries have Edit in Site Manager / Add to site manager / Delete current site); Connection type (FTP / SFTP over SSH / FTP using Implicit SSL / FTP using Explicit SSL (AUTH SSL) / FTP using Explicit SSL (AUTH TLS)); Address or URL (accepts `ftp://`, `ftps://`, `sftp://` URLs incl. `user:pass@host:port/path`); User Name; Anonymous (checkbox); Password; Port (21/990/22); Remote path; Proxy server (override). Advanced settings require the Site Manager. Add Current Site (Sites menu) saves a connected Quick Connect session into a chosen group with a name. [V]

## 7. Protocol features and FTP commands used

| Feature / command | Support and control | Conf |
|---|---|---|
| FEAT | Sent on connect to discover features; per-site "Site does not support FEAT command" disables it. Added 3.0 | [V] |
| CLNT | Sent (client identification). Added 3.0 | [V] |
| OPTS UTF8 ON | Tied to Character Encoding = UTF-8/Auto when FEAT lists UTF8 | [M] |
| LIST / LIST -al / custom | List command + List parameters (section 2.2) | [V] |
| MLSD / MLST | Default list method when FEAT advertises it (added 3.6); MLST used for single-item size/date; parser fixes for PS3/NcFTPd/unix.mode | [V] |
| STAT -l (STAT-L) | List over the control channel, per-site option | [V] |
| SYST | Used to detect server type and pick a list parser (UNIX:L8/MVS overrides, mTCP/PS3 special-casing, MacOS Peter's Server) | [V] |
| SIZE | Before transfers for file-exist rules and resume; handles "213 <n> bytes" replies; hidden SIZE to target before FXP | [V] |
| MDTM | Read file date; part of "Request size/date prior to transfer" and time-zone handling | [V] |
| MFMT / set date | "Preserve file Date" on upload/FXP sets the server date after transfer as a separate step; exact command (MFMT vs MDTM-with-arg vs SITE UTIME) not named in sources read | [V]/[?] |
| REST | Resume downloads/uploads (Resume Support auto/yes/no; rollback KB option; binary-only resume option) | [V] |
| APPE | Optional upload resume instead of REST+STOR (global + per-site) | [V] |
| STOR / RETR | Transfers | [V] |
| PASV / PORT | Data mode global + per site; local port range; forced IP; "use site IP for passive" tri-state | [V] |
| EPSV / EPRT | IPv6 data connections ("SSL session re-use when using active mode (PORT/EPRT)", IPv6 connect support 4.0); not exposed as an option | [V] |
| ABOR | Used to abort transfers/FXP; special handling of "550 Active transfer in process, terminate with ABOR" | [V] |
| NOOP / PWD / CWD / LIST | Keep-alive command choices; NOOP-during-transfer optional (interval = INI SKAI) | [V] |
| PRET | Sent automatically when supported (drftpd); added 3.0 (section 5.4) | [V] |
| MODE Z | zlib compression for list/download/upload/FXP, level via Zlib_Level; status-bar indicator | [V] |
| AUTH TLS / AUTH SSL | Chosen by connection type (explicit); implicit = TLS on connect | [V] |
| PBSZ / PROT | PROT P/C driven by Secure file listing / Secure File Transfers; fallback on 534 (RFC 2228); PBSZ 0 | [V]/[M] |
| CCC | "After login use Clear Command Channel" (added 3.4) | [V] |
| SSCN | Secure FXP (added 3.0; automatic switching 4.2.2) | [V] |
| CPSV | Not mentioned anywhere in help or full changelog | [?] |
| SSL session reuse | On data connections, incl. active mode (4.1.7, 5.1.0.3818) | [V] |
| X.509 client cert / server verify | Client cert per site; server cert trust-on-first-use + Windows store + SAN verify (4.2.2); ca_root.pem | [V] |
| Ident (RFC 1413) | Built-in ident server (section 1.11), per-site user ID | [V] |
| ACCT | Account field (sent on 332) | [V] |
| SITE commands | Via custom commands / raw; CHMOD via dialog; downloadable sets for glftpd/ioFTPD/etc. | [V] |
| XCRC / XMD5 / XSHA1 / HASH | Not in help; 5.x custom-command hash macros `/crc32 /md5 /sha1` exist but it is not confirmed whether they use server XCRC/XMD5/XSHA1 or local hashing | [?] |
| XDUPE | glftpd XDUPE modes 2-3 (added 1.4) | [V] |
| S/KEY one-time password | Automatic OTP detection for secure login (added 1.4, "Features" page) | [V] |
| HOST / LANG / ALLO / TVFS | Not documented as used | [?] |
| IPv6 | Connect, parsing `[addr]:port`, copy-to-clipboard formatting (4.0, 5.1) | [V] |

## Sources

Primary (read in full this session):
- FlashFXP help, static mirror (help build June 2013 = FlashFXP 4.4): https://documentation.help/FlashFXP/ — all 115 topics, including preferences_*, site_manager_*, connection_*, transfer_*, interface_*, queue_*, file_transfer_rules, creating_a_file_transfer_rule, selective_transfer_rules_dialog, custom_commands_dialog, command_line_switches, ini_settings, custom_data_file_locations, application_password_protection, administrative_lockdown_controls, tools_menu, *_menu, *_right_click, howto_proftpd/wuftpd/msiis, ssl_certificate_manager_dialog, create_new_*_dialog, import_certificate_dialog, pattern_matching, queue_format.
- FlashFXP help, 5.x (help builds Jan 2017 / May 2015), via Wayback Machine `https://web.archive.org/web/*/https://www.flashfxp.com/webhelp/Topics/*.htm` — site-manager-general-tab, site-manager-ftp-tab, site-manager-ftp-options-tab, site-manager-ftp-ssl-tab, site-manager-ftp-transfer-tab, site-manager-ftp-advanced-tab, site-manager-sftp-*, connection-proxy, administrative-lockdown-controls, custom-data-file-locations, custom-commands, whats-new, IDH-730 (Advanced Application Settings /set), IDH-580 (FTP+SSL ciphers), IDH-590 (SFTP ciphers), filters-skip-list/priority-list/highlight-tab, schedule-at-dialog, create-new-rsa-dsa-key, and diffs of ~70 more pages against the 4.4 mirror; help TOC via webhelp/Navi.htm.
- FlashFXP changelog, complete, via Wayback: flashfxp.com/history and /history-53 /history-52 /history-51 /history-50 /history-44 /history-43 /history-42 /history-41 /history-40 /history-36 /history-34 /history-30 /history-20 /history-10 (covers 1.x through 5.4.0.3970, 2017).
- Sites.dat password scheme and INI keys: Metasploit `post/windows/gather/credentials/flashfxp.rb` (raw.githubusercontent.com) — magic key `yA36zA48dEhfrvghGRg57h5UlDv3`, decrypt() reproduced in 10.3; corroborated by Full-Disclosure 2011-05 (seclists.org/fulldisclosure/2011/May/216) and EDB-22564 / BID 7499.
- INI-only settings forum FAQ (archived): flashfxp.com forum thread 982 ("Complete List of .ini only settings").
- Secondary/cross-checks: Wikipedia FlashFXP; SmartFTP KB 2756 (imports FlashFXP Sites.dat); FileZilla ticket #2595 (no FlashFXP importer); softpedia/neowin changelog fragments.

Could not reach: live flashfxp.com/webhelp (Cloudflare 403 to automated clients); a handful of 5.x help pages that return 404 in the archive (command-tokens, token-modifiers, mask-modifiers, custom-command-list, custom-command-examples, date-time-tokens, Date-Time-Format-Strings, pattern-matching-regex, silent-installation-installer-switches, upgrading-from-4x, and the 5.x per-tab pages site-manager-options/connection/transfer/sftp-tab); forum threads 13449/14437/11310/14251 (archive 404).

## Gaps (what could not be verified, and how to close it)

1. Exact 5.x Site Manager tab assignment. The 5.1 redesign split options across General/Options/Connection/Transfer/FTP/SSL/SFTP tabs, but the per-tab 5.x help pages are 404/403. Every option is captured (from the 4.x pages + the 5.x FTP/SSL pages), only its 5.x tab is sometimes inferred (`tab [?]`). Close by: installing FlashFXP 5.4 (Wine or Windows VM) and screenshotting each Site Manager tab.
2. Complete Sites.dat key names. Verified: section=site name, `IP`, `port`, `user`, `pass`. The keys for remote/local path, connection type, SSL/encoding flags, proxy, time zone, per-site options, stats are not documented. Close by: creating one site of each connection type in FlashFXP 5.4 and reading the resulting Sites.dat / Quick.dat (plain INI when APP is off).
3. APP-encrypted data files. Cipher/KDF for the "320-bit hash" strong mode is not named. Importers can only read non-APP files. Close by: enabling APP and inspecting the file header, or decompiling; practically, require the user to disable APP before import.
4. Full 5.x custom-command macro and token reference (sections 6.6) — only what changelogs name is verified; the authoritative pages are unreachable. Close by: reading the help inside an installed 5.4, or re-fetching when flashfxp.com stops blocking.
5. CPSV and secure-FXP fallback-to-clear behaviour (section 5.3) — SSCN confirmed, CPSV never mentioned. Close by: packet-capturing a secure FXP between two glftpd/drftpd servers from FlashFXP 5.4.
6. MFMT vs other date-set command, and XCRC/XMD5/XSHA1/HASH vs local hashing for the `/crc32 /md5 /sha1` macros (section 7). Close by: a session log (`session.log`) of a transfer with "Preserve file date" on and of a hash macro.
7. Import Sites "Format" dropdown full list and the `.ftp` XML schema (section 10.6). Close by: opening the Import dialog in 5.4 and exporting a sample `.ftp`.
8. Several defaults (checkbox on/off out of the box, default File Transfer Rule set, Quick Connect history count beyond "50") are not stated in the help. Close by: inspecting a fresh FlashFXP.ini.
9. Silent-installer switch list (section 10.8). Close by: the unreachable help page, or `flashfxp_setup.exe /?`.

Overall confidence: the option *set* for Preferences, Site Manager, Queue, File Transfer Rules, FXP, proxy, SFTP, menus and config files is believed complete for 4.4 and largely for 5.4; the main residual risks are (a) 5.x tab placement and (b) exact Sites.dat field names — both trivially closed by one run of FlashFXP 5.4 with APP disabled.
