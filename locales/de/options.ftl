# Das Einstellungsfenster: seine eigenen Texte, die Namen seiner Bereiche und eine
# Beschriftung für jede Einstellung. Wo FlashFXP eine Beschriftung hat, wird diese verwendet.

prefs-title = Einstellungen
prefs-search = Optionen suchen
prefs-nothing-found = Keine Option entspricht der Suche.
prefs-apply = Übernehmen
prefs-restore-defaults = Standardwerte wiederherstellen
prefs-structured-hint = Wird vorerst als Text bearbeitet. Ein ungültiger Wert wird nicht gespeichert.
prefs-invalid = Dieser Wert ist ungültig: { $reason }
prefs-saved = Einstellungen gespeichert.
prefs-add-line = Ein Eintrag pro Zeile
prefs-proxy-name = Name
prefs-proxy-add = Proxy hinzufügen
prefs-proxy-type = Typ
prefs-proxy-ask = Passwort beim Verbinden abfragen
prefs-proxy-vault-locked = Der Tresor ist gesperrt: Die eingegebenen Proxy-Passwörter wurden nicht gespeichert.
prefs-proxy-password-hint = leer lassen, um das gespeicherte zu behalten

## Bereiche
prefs-section-general = Allgemein
prefs-section-behaviour = Optionen
prefs-section-actions = Aktionen
prefs-section-confirmations = Bestätigungen
prefs-section-updates = Live-Update
prefs-section-logging = Protokollierung
prefs-section-sounds = Klangereignisse
prefs-section-view_edit = Dateien anzeigen und bearbeiten
prefs-section-connection = Verbindung
prefs-section-ident = Ident
prefs-section-proxies = Proxy
prefs-section-sftp = SFTP-Verschlüsselung
prefs-section-transfer = Übertragung
prefs-section-filters = Filter
prefs-section-rules = Regeln für Dateiübertragungen
prefs-section-interface = Oberfläche
prefs-section-colours = Farben
prefs-section-file_browser = Dateibrowser
prefs-section-fonts = Schriftarten
prefs-section-graph = Diagramm
prefs-section-site = Standardwerte für Server

## Gruppen der serverbezogenen Optionen
prefs-group-listing = Dateiliste
prefs-group-data = Datenverbindung
prefs-group-connection = Verbindung
prefs-group-keep_alive = Keep-Alive
prefs-group-encryption = Verschlüsselung
prefs-group-transfer = Übertragung
prefs-group-browsing = Navigation
prefs-group-sftp = SFTP
prefs-group-glftpd = glftpd

## Allgemein
opt-general-anonymous_email = E-Mail-Adresse für anonymes FTP
opt-general-status_line_limit = Maximale Zeilenzahl im Statusfenster einer Sitzung
opt-general-quick_connect_history = Anzahl der Schnellverbindungen im Verlauf
opt-general-default_download_folder = Standard-Downloadordner
opt-general-use_last_working_folder = Letzten Arbeitsordner verwenden
opt-general-restore_queue_dialog = Warteschlange: beim Start Dialog zum Wiederherstellen anzeigen
opt-general-autosave_queue_on_change = Warteschlange: bei Änderungen automatisch speichern
opt-general-autosave_queue_on_exit = Warteschlange: beim Beenden automatisch speichern
opt-general-language = Sprache
opt-general-unlock_from_keyring = Master-Passwort im Anmeldeinformationsspeicher des Systems aufbewahren

## Optionen
opt-behaviour-minimize_to_tray = In den Infobereich minimieren
opt-behaviour-tab_switches_lists = Tabulatortaste wechselt zwischen den Dateilisten (wie in v2.x)
opt-behaviour-extended_tray_tooltip = Erweitertes Tooltip-Fenster im Infobereich
opt-behaviour-activate_on_connect = Fenster beim Verbinden aktivieren
opt-behaviour-popup_login_messages = Anmeldemeldungen in eigenem Fenster anzeigen
opt-behaviour-open_site_manager_on_startup = Serververwaltung beim Start öffnen
opt-behaviour-start_with_transfer_status = Mit Fehler-/Übertragungsstatus starten
opt-behaviour-remember_last_site = Zuletzt verwendeten Server in der Serververwaltung merken
opt-behaviour-enter_folder_after_create = Ordner nach dem Erstellen öffnen
opt-behaviour-semicolon_separates_raw_commands = Semikolon (;) als Trennzeichen zwischen direkten Befehlen auswerten
opt-behaviour-quick_connect_in_history = Schnellverbindungen in den Verlauf aufnehmen
opt-behaviour-reveal_password = Sicherheit: Passwort beim Auswählen des Passwortfelds anzeigen
opt-behaviour-screen_reader_caption = Für Screenreader geeigneter Titel in der Taskleiste
opt-behaviour-single_colour_icon = Einfarbiges Anwendungssymbol verwenden

## Aktionen
opt-actions-drag_drop = Ziehen und Ablegen
opt-actions-drag_from_system = Ziehen und Ablegen aus dem Dateimanager
opt-actions-local_to_local = Ziehen und Ablegen: lokal zu lokal
opt-actions-double_click_local = Doppelklick: lokale Dateiliste
opt-actions-double_click_remote = Doppelklick: entfernte Dateiliste
opt-actions-double_click_queue = Doppelklick: Warteschlange
opt-actions-enter_local = Eingabetaste: lokale Dateiliste
opt-actions-enter_remote = Eingabetaste: entfernte Dateiliste
opt-actions-clipboard_monitor = Zwischenablage auf URLs überwachen
opt-actions-clipboard_auto_transfer = Zwischenablage: automatisch übertragen

## Bestätigungen
opt-confirmations-delete = Dateien/Ordner löschen
opt-confirmations-move_items = Dateien/Ordner verschieben
opt-confirmations-clear_queue = Warteschlange leeren
opt-confirmations-delete_queue_items = Elemente der Warteschlange löschen
opt-confirmations-exit_with_queue = Beenden bei nicht leerer Warteschlange
opt-confirmations-exit_during_transfer = Beenden während einer Übertragung
opt-confirmations-save_site_changes = Änderungen an Servern in der Serververwaltung speichern
opt-confirmations-delete_saved_queue = Warteschlange im Dialog zum Wiederherstellen löschen

## Live-Update
opt-updates-check_automatically = Automatisch nach Updates suchen
opt-updates-check_every_days = Alle N Tage suchen
opt-updates-channel = Versionstyp
opt-updates-web_proxy = Update-Suche: Verbindungsart
opt-updates-web_proxy_address = Update-Suche: Proxyadresse
opt-updates-web_proxy_port = Update-Suche: Proxyport
opt-updates-web_proxy_user = Update-Suche: Proxybenutzer

## Protokollierung
opt-logging-enabled = Globale Protokollierung aktivieren
opt-logging-session_folders = Protokolle in eigenen Ordnern je Sitzung speichern
opt-logging-keep_logs = Anzahl der auf dem Datenträger aufbewahrten Protokolle (0 = unbegrenzt)
opt-logging-limit_megabytes = Größe des Sitzungsprotokolls begrenzen (MB)
opt-logging-folder = Protokollordner
opt-logging-session = Protokoll: Sitzung
opt-logging-uploads = Protokoll: Uploads
opt-logging-downloads = Protokoll: Downloads
opt-logging-site_to_site = Protokoll: Server zu Server
opt-logging-successful = Dateiübertragungen protokollieren: erfolgreiche
opt-logging-failed = Dateiübertragungen protokollieren: fehlgeschlagene
opt-logging-skipped = Dateiübertragungen protokollieren: übersprungene
opt-logging-summary = Dateiübertragungen protokollieren: Zusammenfassung

## Klangereignisse
opt-sounds-enabled = Klangereignisse aktivieren
opt-sounds-connect = Klang: Verbindung hergestellt
opt-sounds-disconnect = Klang: Verbindung getrennt
opt-sounds-connection_lost = Klang: Verbindung verloren
opt-sounds-queue_complete = Klang: Warteschlange abgeschlossen
opt-sounds-error = Klang: Fehler
opt-sounds-file_exists = Klang: Datei existiert bereits
opt-sounds-keep_alive_sent = Klang: Keep-Alive gesendet
opt-sounds-transfer_error = Klang: Übertragungsfehler
opt-sounds-schedule_start = Klang: Zeitplan gestartet
opt-sounds-schedule_end = Klang: Zeitplan beendet
opt-sounds-search_completed = Klang: Dateisuche auf dem Server abgeschlossen
opt-sounds-space_calculated = Klang: Speicherplatzberechnung auf dem Server abgeschlossen
opt-sounds-edit_uploaded = Klang: Upload nach entfernter Bearbeitung abgeschlossen

## Dateien anzeigen und bearbeiten
opt-view_edit-viewer = Standard-Dateibetrachter
opt-view_edit-editor = Standard-Dateieditor
opt-view_edit-on_save = Entfernte Bearbeitung: Standardaktion beim Speichern
opt-view_edit-show_active_edits = Fenster der aktiven Bearbeitungen beim Bearbeiten einer Datei anzeigen
opt-view_edit-remember_history = Bearbeitungsverlauf merken
opt-view_edit-history_includes_uploads = Uploads in den Bearbeitungsverlauf aufnehmen
opt-view_edit-backup_before_upload = Beim Upload eine Sicherungskopie der Originaldatei anlegen
opt-view_edit-temporary_folder = Ordner für angezeigte oder bearbeitete Dateien

## Verbindung
opt-connection-quality_of_service = Netzwerkfreundliches QoS
opt-connection-limit_active_ports = Aktiver Modus (PORT): lokalen Portbereich begrenzen
opt-connection-active_port_minimum = Aktiver Modus: niedrigster Port
opt-connection-active_port_maximum = Aktiver Modus: höchster Port
opt-connection-active_address = Im aktiven Modus diese IP-Adresse erzwingen
opt-connection-active_address_only_when_needed = Diese IP nur bei anderen Ports als 21 und bei SSL/TLS-Verbindungen verwenden
opt-connection-listing_cache_megabytes = Speicher für zwischengespeicherte Dateilisten (MB)
opt-connection-nat_workaround = Router umgehen, die FTP-Befehle umschreiben

## Ident
opt-ident-enabled = Ident aktivieren
opt-ident-only_while_connecting = Ident: nur beim Verbindungsaufbau aktivieren
opt-ident-user = Ident: Benutzerkennung
opt-ident-system = Ident: System
opt-ident-port = Ident: Port

## Proxy
opt-proxies-profiles = Proxyserver
opt-proxies-default_profile = Standard-Proxyserver

## SFTP-Verschlüsselung
opt-sftp-ciphers = SFTP-Chiffren in bevorzugter Reihenfolge
opt-sftp-macs = SFTP-MACs in bevorzugter Reihenfolge
opt-sftp-no_compression_on_local_network = SFTP-Komprimierung: bei Übertragungen im lokalen Netzwerk deaktivieren

## Übertragung
opt-transfer-mode = Übertragungsmodus (Standard)
opt-transfer-smart_mode = Bei „Automatisch“ intelligente Moduswahl verwenden
opt-transfer-on_complete = Nach Abschluss der Übertragung (Standard)
opt-transfer-retry_failed_before_completing = Nach Abschluss der Übertragung: fehlgeschlagene Übertragungen zuerst zurücksetzen und wiederholen
opt-transfer-confirm_completion_action = Nach Abschluss der Übertragung: Bestätigung anzeigen
opt-transfer-retry_at_bottom = Fehlgeschlagene Übertragungen wiederholen: zuerst ans Ende der Warteschlange verschieben
opt-transfer-retry_uploads = Fehlgeschlagene Übertragungen wiederholen: Uploads, N-mal
opt-transfer-retry_downloads = Fehlgeschlagene Übertragungen wiederholen: Downloads, N-mal
opt-transfer-retry_site_to_site = Fehlgeschlagene Übertragungen wiederholen: Server zu Server, N-mal
opt-transfer-check_free_space = Vor dem Download freien Speicherplatz prüfen
opt-transfer-flash_on_complete = Fenster nach Abschluss der Übertragung blinken lassen
opt-transfer-remove_empty_folder_on_failure = Leeren Ordner bei fehlgeschlagenem Upload entfernen
opt-transfer-follow_symbolic_links = Symbolischen Links rekursiv folgen
opt-transfer-close_unused_connections = Ungenutzte Serververbindungen während der Übertragung schließen
opt-transfer-remove_failed_from_queue = Fehlgeschlagene Übertragungen aus der Warteschlange entfernen
opt-transfer-stalled_seconds = Übertragung neu starten, wenn N Sekunden lang keine Daten übertragen werden
opt-transfer-no_mode_z_on_local_network = MODE Z: für Server im lokalen Netzwerk deaktivieren
opt-transfer-mode_z_level = MODE Z: Komprimierungsstufe
opt-transfer-no_speed_limit_on_local_network = Geschwindigkeitsbegrenzungen: für Server im lokalen Netzwerk deaktivieren
opt-transfer-disk_buffer_kilobytes = Datenträgerpuffer (KB)
opt-transfer-measure_local_folders = Größe lokaler Ordner im Hintergrund ermitteln
opt-transfer-run_after_transfer = Programm, das nach jeder Übertragung ausgeführt wird
opt-transfer-run_after_transfer_arguments = Argumente für das nach jeder Übertragung ausgeführte Programm
opt-transfer-caption_transfer = Fenstertitel während einer Übertragung
opt-transfer-caption_site_to_site = Fenstertitel während einer Übertragung von Server zu Server

## Filter
opt-filters-ascii = Als Text (ASCII) übertragene Dateien
opt-filters-skiplist = Überspringliste
opt-filters-skiplist_enabled = Überspringliste aktivieren
opt-filters-skip_empty_files = 0-Byte-Dateien überspringen
opt-filters-skip_empty_folders = Leere Ordner überspringen
opt-filters-skipped_colour = Farbe übersprungener Elemente
opt-filters-skip_when = Wann übersprungen wird
opt-filters-priority = Prioritätsliste
opt-filters-highlights = Hervorhebungen
opt-filters-highlights_enabled = Hervorhebungen aktivieren
opt-filters-selective = Sätze für selektive Übertragungen

## Regeln für Dateiübertragungen
opt-rules-rules = Regeln für Dateiübertragungen
opt-rules-no_match = Wenn keine Regel zutrifft
opt-rules-on_error = Bei Übertragungsfehler
opt-rules-ask_timeout_seconds = Bei Nachfrage N Sekunden warten, dann überschreiben (0 = warten)
opt-rules-rollback_kb = Rücksprung in KB bei fortgesetzten Downloads
opt-rules-resume_binary_only = Nur im Binärmodus übertragene Dateien fortsetzen
opt-rules-request_size_and_date = Größe/Datum vor der Übertragung abfragen
opt-rules-preserve_date_upload = Dateidatum beibehalten: Upload
opt-rules-preserve_date_download = Dateidatum beibehalten: Download
opt-rules-preserve_date_site_to_site = Dateidatum beibehalten: Server zu Server

## Oberfläche
opt-interface-theme = Design
opt-interface-panes = Anordnung: Hauptbereiche
opt-interface-queue_and_status = Anordnung: Warteschlange und Status
opt-interface-folder_tree = Anordnung: Ordnerbaum
opt-interface-queue_position = Position: Warteschlange und Status
opt-interface-graph_position = Position: Übertragungsdiagramm
opt-interface-list_style = Symbole der Dateiliste
opt-interface-break_menu_at = Menüs umbrechen nach (Zeilen)
opt-interface-speed_format = Geschwindigkeitsformat
opt-interface-size_format = Größenformat
opt-interface-show_left_tree = Linken Ordnerbaum anzeigen
opt-interface-show_right_tree = Rechten Ordnerbaum anzeigen
opt-interface-show_status = Statusfenster anzeigen
opt-interface-show_queue = Warteschlangenfenster anzeigen
opt-interface-show_raw_command_line = Eingabezeile für direkte Befehle anzeigen
opt-interface-show_graph = Diagramm anzeigen
opt-interface-log_timestamps = Statusfenster: Zeitstempel
opt-interface-log_side_tags = Statusfenster: Kennungen

## Farben
opt-colours-list_text = Dateiliste: Text
opt-colours-list_background = Dateiliste: Hintergrund
opt-colours-list_background_offline = Dateiliste: Hintergrund (offline)
opt-colours-bar_active = Informationsleiste: aktiv
opt-colours-bar_normal = Informationsleiste: normal
opt-colours-log_command = Statusfenster: Befehl
opt-colours-log_reply_left = Statusfenster: Antwort des linken Servers
opt-colours-log_reply_right = Statusfenster: Antwort des rechten Servers
opt-colours-log_error = Statusfenster: Fehler
opt-colours-log_info = Statusfenster: Information
opt-colours-log_queue_completed = Statusfenster: Warteschlange abgeschlossen
opt-colours-log_url = Statusfenster: URL
opt-colours-log_background = Statusfenster: Hintergrund
opt-colours-progress_existing = Fortschrittsbalken: vorhandener Fortschritt
opt-colours-progress_new = Fortschrittsbalken: neuer Fortschritt
opt-colours-progress_blend = Fortschrittsbalken: an das Design angleichen

## Dateibrowser
opt-file_browser-sort_local = Standardsortierung: lokal
opt-file_browser-sort_local_descending = Standardsortierung: lokal, absteigend
opt-file_browser-sort_remote = Standardsortierung: entfernt
opt-file_browser-sort_remote_descending = Standardsortierung: entfernt, absteigend
opt-file_browser-autosize_file_columns = Spaltenbreite der Dateiliste automatisch anpassen
opt-file_browser-autosize_queue_columns = Spaltenbreite der Warteschlange automatisch anpassen
opt-file_browser-folders_first = Ordner oben gruppieren
opt-file_browser-links_after_folders = Symbolische Links auf Ordner unter den normalen Ordnern gruppieren
opt-file_browser-full_row_select = Ganze Zeile markieren
opt-file_browser-grid_lines = Gitternetzlinien
opt-file_browser-tree_auto_expand = Ordnerbaum: Ordner automatisch aufklappen
opt-file_browser-tree_double_click = Ordnerbaum: Ordnerwechsel per Doppelklick
opt-file_browser-show_hidden_local = Lokaler Browser: versteckte Dateien, Ordner und Laufwerke anzeigen
opt-file_browser-show_hidden_remote = Server-Fenster: versteckte Dateien anzeigen (Namen, die mit einem Punkt beginnen)
opt-file_browser-folders_in_selection_size = Ordner in die Größe der Auswahl einrechnen
opt-file_browser-delete_to_bin = Lokale Dateien in den Papierkorb verschieben

## Schriftarten
opt-fonts-application = Schriftart: Anwendung
opt-fonts-file_list = Schriftart: Dateiliste
opt-fonts-status = Schriftart: Statusfenster
opt-fonts-queue = Schriftart: Warteschlangenfenster
opt-fonts-graph = Schriftart: Diagramm

## Diagramm
opt-graph-clear_on_connect = Diagramm beim Verbinden leeren
opt-graph-monitor = Diagramm: Überwachung
opt-graph-scale = Diagramm: Skalenwerte
opt-graph-no_hint = Diagramm: Hinweisfenster deaktivieren
opt-graph-grid = Diagramm: Gitterstil
opt-graph-kind = Diagramm: Typ
opt-graph-maximum_kbps = Diagramm: Höchstwert (KB/s)
opt-graph-colour_transfer = Diagrammfarbe: Übertragung
opt-graph-colour_text = Diagrammfarbe: Text
opt-graph-colour_grid = Diagrammfarbe: Gitter
opt-graph-colour_border = Diagrammfarbe: Rahmen
opt-graph-colour_graph_background = Diagrammfarbe: Diagrammhintergrund
opt-graph-colour_background = Diagrammfarbe: Hintergrund

## Standardwerte für Server
opt-site-list_command = Listenbefehl
opt-site-list_parameters = Listenparameter
opt-site-cache_directories = Ordner zwischenspeichern
opt-site-cache_refresh_on_transfer = Ordner-Cache: bei Dateiübertragung aktualisieren
opt-site-cache_expiry_minutes = Ordner-Cache: nach N Minuten verwerfen (0 = nie)
opt-site-character_encoding = Zeichenkodierung
opt-site-strict_character_encoding = Strikte Zeichenkodierung
opt-site-use_feat = Server nach seinen Funktionen fragen (FEAT)
opt-site-data_mode = Modus der Datenverbindung
opt-site-passive_address = Adresse für Verbindungen im passiven Modus
opt-site-use_active_address = Im aktiven Modus eigene IP-Adresse erzwingen
opt-site-resume_support = Unterstützung für Fortsetzen
opt-site-resume_uploads_with_appe = APPE zum Fortsetzen von Uploads verwenden
opt-site-pret = PRET vor Übertragungen senden
opt-site-mode_z_list = Komprimierung (MODE Z): Dateiliste
opt-site-mode_z_upload = Komprimierung (MODE Z): Upload
opt-site-mode_z_download = Komprimierung (MODE Z): Download
opt-site-mode_z_site_to_site = Komprimierung (MODE Z): Server zu Server
opt-site-connect_timeout_seconds = Zeitlimit für den Verbindungsaufbau (Sekunden)
opt-site-retry_delay_seconds = Wartezeit zwischen Versuchen (Sekunden)
opt-site-retry_count = Anzahl der Wiederholungen
opt-site-bind_address = Socket an lokale IP-Adresse binden
opt-site-ident_user = Ident-Benutzerkennung
opt-site-send_buffer = TCP/IP-Puffergröße: Senden
opt-site-receive_buffer = TCP/IP-Puffergröße: Empfangen
opt-site-keep_alive = Keep-Alive gegen Leerlauftrennung senden
opt-site-keep_alive_command = Keep-Alive: Befehl
opt-site-keep_alive_interval_seconds = Keep-Alive: Intervall (Sekunden)
opt-site-keep_alive_stop_after_minutes = Keep-Alive: nach N Minuten beenden (0 = nie)
opt-site-noop_during_transfer = NOOP-Befehl während der Übertragung senden (nicht empfohlen)
opt-site-noop_during_transfer_interval_seconds = NOOP während der Übertragung: Intervall (Sekunden)
opt-site-secure_listing = Dateiliste verschlüsseln
opt-site-secure_transfers = Dateiübertragungen verschlüsseln
opt-site-secure_site_to_site = Übertragungen von Server zu Server verschlüsseln
opt-site-allow_clear_site_to_site = Unverschlüsselte Übertragungen von Server zu Server erlauben, wenn Verschlüsselung nicht möglich ist
opt-site-check_data_certificate = Zertifikat der Datenverbindungen prüfen
opt-site-clear_command_channel = Nach der Anmeldung Clear Command Channel (CCC) verwenden
opt-site-tls_compression = TLS: Komprimierung verwenden (veraltet)
opt-site-tls_ciphers = TLS: Chiffren (veraltet)
opt-site-tls_minimum_version = TLS: niedrigste Protokollversion
opt-site-download_limit_kbps = Geschwindigkeitsbegrenzung: Download (KB/s, 0 = keine)
opt-site-upload_limit_kbps = Geschwindigkeitsbegrenzung: Upload (KB/s, 0 = keine)
opt-site-case_conversion_upload = Groß-/Kleinschreibung der Dateinamen umwandeln: Upload
opt-site-case_conversion_download = Groß-/Kleinschreibung der Dateinamen umwandeln: Download
opt-site-case_conversion_site_to_site = Groß-/Kleinschreibung der Dateinamen umwandeln: Server zu Server
opt-site-site_to_site_method = Methode von Server zu Server
opt-site-source_uses_active_mode = Server zu Server: als Quelle den aktiven Modus verwenden (PORT)
opt-site-target_uses_passive_mode = Server zu Server: als Ziel den passiven Modus verwenden (PASV)
opt-site-simultaneous_transfers = Gleichzeitige Übertragungen über getrennte Verbindungen
opt-site-use_skiplist = Überspringliste verwenden
opt-site-skiplist = Eigene Überspringliste
opt-site-transfer_rules = Eigene Regeln für Dateiübertragungen
opt-site-synchronized_browsing = Synchrones Navigieren beim Verbinden aktivieren
opt-site-http_url = Zuordnung für „URL kopieren“: HTTP-URL
opt-site-http_root_path = Zuordnung für „URL kopieren“: Web-Stammverzeichnis des Servers
opt-site-sftp_version = SFTP: Protokollversion
opt-site-sftp_compression = SFTP: Komprimierung aktivieren
opt-site-sftp_ciphers = SFTP: eigene Chiffren in bevorzugter Reihenfolge
opt-site-sftp_macs = SFTP: eigene MACs in bevorzugter Reihenfolge
opt-site-sftp_server = SFTP: eigenes Serverprogramm
opt-site-kill_ghost_logins = Bei „zu viele Verbindungen“ erneut anmelden, um verwaiste Verbindungen zu trennen

## Die Alternativen der Einstellungen, die eine Auswahl sind
choice-active = Aktiv (PORT)
choice-always = Immer
choice-announced = Wie vom Server gemeldet
choice-ansi = ANSI
choice-ascii = Text (ASCII)
choice-ask = Nachfragen
choice-attributes = Attribute
choice-auto = Automatisch
choice-automatic = Automatische Übertragungen
choice-beta = Beta
choice-binary = Binär
choice-both = Beide
choice-bottom = Unten
choice-bytes = Bytes
choice-continuously = Fortlaufend
choice-copy = Kopieren
choice-custom = Benutzerdefiniert
choice-cwd = CWD
choice-dark = Dunkel
choice-date = Datum
choice-details = Details
choice-direct = Direkt (FXP)
choice-disconnect = Trennen
choice-dotted = Gepunktet
choice-during-transfer = Während Übertragungen
choice-edit = Bearbeiten
choice-execute = Öffnen
choice-extension = Erweiterung
choice-first-upper = Erster Buchstabe groß
choice-group = Gruppe
choice-hibernate = Ruhezustand
choice-horizontal = Horizontal
choice-idle = Nichts tun
choice-indirect = Indirekt (über diesen Computer)
choice-kilobits-per-second = kbit/s
choice-kilobytes = Kilobyte
choice-kilobytes-per-second = KB/s
choice-large-icons = Große Symbole
choice-left = Links
choice-light = Hell
choice-line = Linie
choice-list = LIST
choice-log-off = Abmelden
choice-lower = Kleinbuchstaben
choice-manual = Manuelle Übertragungen
choice-mlsd = MLSD
choice-move = Verschieben
choice-name = Name
choice-never = Nie
choice-no = Nein
choice-none = Keine
choice-noop = NOOP
choice-nothing = Nichts
choice-off = Aus
choice-on = Ein
choice-open-both = Beide öffnen
choice-open-source = Quelle öffnen
choice-open-target = Ziel öffnen
choice-overwrite = Überschreiben
choice-owner = Besitzer
choice-passive = Passiv (PASV)
choice-previous = Wie beim letzten Mal
choice-prompt = Nachfragen
choice-pwd = PWD
choice-queue = Einreihen
choice-quit = Anwendung beenden
choice-refresh = Dateiliste aktualisieren
choice-rename = Umbenennen
choice-resume = Fortsetzen
choice-right = Rechts
choice-shut-down = Herunterfahren
choice-site-address = Eigene Adresse des Servers
choice-size = Größe
choice-skip = Überspringen
choice-sleep = Energie sparen
choice-small-icons = Kleine Symbole
choice-solid = Durchgehend
choice-stable = Stabil
choice-stat-l = STAT -l
choice-system = Wie das System
choice-three-d = 3D
choice-tls10 = TLS 1.0
choice-tls11 = TLS 1.1
choice-tls12 = TLS 1.2
choice-tls13 = TLS 1.3
choice-top = Oben
choice-transfer = Übertragen
choice-under-queue = Unter der Warteschlange
choice-under-status = Unter dem Statusfenster
choice-upload = Hochladen
choice-upper = Großbuchstaben
choice-use-rules = Regeln anwenden
choice-utf8 = UTF-8
choice-v2 = 2
choice-v3 = 3
choice-v4 = 4
choice-v5 = 5
choice-v6 = 6
choice-vertical = Vertikal
choice-view = Anzeigen
choice-while-connected = Solange verbunden
choice-yes = Ja

# Wo eine Alternative bei einer bestimmten Einstellung etwas anderes bedeutet als sonst.
choice-updates-web_proxy-direct = Direkte Verbindung
choice-interface-list_style-list = Liste
choice-graph-kind-solid = Gefüllt

# The editors of rules, skip list and highlights.
choice-any = Beliebig
choice-smaller = Kleiner
choice-equal = Gleich
choice-larger = Größer
choice-different = Verschieden
choice-older = Älter
choice-newer = Neuer
choice-download = Download
choice-site-to-site = Server zu Server
choice-file-name = Dateiname
choice-folder-name = Ordnername
choice-file-path = Dateipfad
choice-folder-path = Ordnerpfad
prefs-rules-size = Größe am Ziel
prefs-rules-date = Datum am Ziel
prefs-rules-transfer = Übertragung
prefs-rules-action = Aktion
prefs-rules-add = Regel hinzufügen
prefs-skip-pattern = Maske
prefs-skip-compare = Vergleichen mit
prefs-skip-add = Eintrag hinzufügen
prefs-highlight-colour = Farbe
prefs-highlight-add = Hervorhebung hinzufügen
prefs-up = Nach oben
prefs-down = Nach unten
