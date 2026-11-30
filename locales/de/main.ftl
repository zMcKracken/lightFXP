# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Sitzung
menu-session-quick-connect = Schnellverbindung…
menu-session-new = Neue Sitzung
menu-session-exit = Beenden
tray-show = LightFXP anzeigen
menu-sites = Server
menu-sites-manager = Serververwaltung…
menu-sites-key-manager = Schlüsselverwaltung…
menu-sites-import = Server importieren…
menu-queue = Warteschlange
menu-queue-transfer = Warteschlange übertragen
menu-queue-load = Warteschlange laden…
menu-queue-save = Warteschlange speichern…
menu-queue-clear = Warteschlange leeren
menu-commands = Befehle
menu-commands-raw = Direkter Befehl…
menu-commands-edit = Befehle bearbeiten…
menu-tools = Werkzeuge
menu-tools-compare = Ordner vergleichen
menu-tools-find = Dateien auf dem Server suchen…
menu-tools-sync-browsing = Synchrones Navigieren
menu-tools-schedule = Zeitplan…
menu-tools-preferences = Einstellungen…
menu-view = Ansicht
menu-view-theme-dark = Dunkles Design
menu-view-theme-light = Helles Design
menu-view-language = Sprache
menu-view-status = Statusfenster
menu-view-queue = Warteschlangenfenster
menu-view-raw = Direkte Befehlszeile
menu-view-graph = Übertragungsdiagramm
menu-view-left-tree = Linker Ordnerbaum
menu-view-right-tree = Rechter Ordnerbaum
tree-expand = Ordner in { $name } anzeigen
tree-collapse = Ordner in { $name } ausblenden
menu-more = Weitere
log-view-session = Sitzung
log-view-transfers = Übertragungen und Fehler
graph-now = Geschwindigkeit jetzt: { $speed }. Oberer Rand des Diagramms: { $top }.
graph-hint = { $speed }, vor { $seconds } s
menu-help = Hilfe
menu-help-about = Über { -brand }
menu-help-updates = Nach Updates suchen…
updates-title = Updates
updates-checking = Suche nach einer neueren Version…
updates-available = LightFXP { $version } ist verfügbar. Dies ist { $running }.
updates-latest = Dies ist die neueste Version ({ $running }).
updates-failed = Die Suche nach Updates ist fehlgeschlagen: { $reason }
updates-open = Download-Seite öffnen

## Actions

action-ok = OK
action-cancel = Abbrechen
action-connect = Verbinden
action-disconnect = Trennen
action-abort = Stoppen
action-refresh = Aktualisieren
action-transfer = Übertragen
action-queue = Einreihen
action-save = Speichern
action-close = Schließen

## Toolbar

toolbar-quick-connect-hint = Host:Port oder Adresse mit ftp://, ftpes://, sftp://
transfer-mode = Übertragungsmodus
transfer-mode-auto = Automatisch
transfer-mode-binary = Binär
transfer-mode-ascii = ASCII

## File panes

pane-local = Lokal
pane-queue = Warteschlange
pane-status = Status
pane-not-connected = Nicht verbunden
pane-secure = Verschlüsselte Verbindung ({ $protocol })
pane-insecure = Unverschlüsselte Verbindung
pane-path-hint = Ordnerpfad
pane-summary = Ordner: { $folders } · Dateien: { $files } · { $size }
pane-selected = { $count } ausgewählt · { $size }
column-name = Name
column-size = Größe
column-modified = Geändert
column-permissions = Rechte
column-owner = Besitzer

## Queue

queue-items =
    { $count ->
        [one] { $count } Element in der Warteschlange
       *[other] { $count } Elemente in der Warteschlange
    }
queue-column-route = Strecke
queue-column-progress = Fortschritt
queue-kind-download = Download
queue-kind-upload = Upload
queue-kind-fxp = Server zu Server
queue-state-pending = Wartet
queue-state-done = Fertig
queue-state-failed = Fehlgeschlagen

## Status bar

status-idle = Bereit
status-transferring = Übertrage { $name } mit { $speed }

## Live session

queue-kind-copy = Lokale Kopie
action-up = Übergeordneter Ordner
action-delete = Löschen
action-rename = Umbenennen
action-new-folder = Neuer Ordner
action-show-hidden = Versteckte Dateien anzeigen
action-copy-url = URL kopieren
pane-connect = Verbinden
pane-connect-hint = Legt fest, was dieses Fenster zeigt: die Dateien dieses Computers oder einen Server. Mit einem Server in jedem Fenster gehen Dateien direkt von einem Server zum anderen (FXP).
pane-show-local = Dateien dieses Computers
pane-no-sites = Noch keine Server gespeichert
about-description = Client für FTP, FTPS, SFTP und Server-zu-Server-Übertragung (FXP)
about-version = Version { $version }
about-licence = Freie Software: Sie dürfen sie unter den Bedingungen der GNU General Public License, Version 3 oder später, weitergeben und verändern. Es besteht keinerlei Gewährleistung.
files-delete-one = { $name } löschen?
files-delete-many = Die { $count } ausgewählten Elemente löschen?
files-delete-note = Ordner werden mit ihrem gesamten Inhalt gelöscht.
files-delete-bin = Sie kommen in den Papierkorb dieses Computers.
files-rename-label = Neuer Name
files-new-folder-label = Ordnername
raw-command-hint = Direkter Befehl für das aktive Fenster
toolbar-password-hint = Passwort
certificate-title = Unbekanntes Zertifikat
certificate-question = Der Server { $host } hat ein nicht vertrauenswürdiges Zertifikat vorgelegt.
certificate-reason = Grund: { $reason }
certificate-fingerprint = SHA-256-Fingerabdruck
certificate-trust = Vertrauen und verbinden
encryption-title = Veraltete Verschlüsselung
encryption-question = Der Server { $host } bietet nur Verschlüsselung an, die nicht mehr als sicher gilt.
encryption-explanation = Er hat keine Protokollversion und kein Verschlüsselungsverfahren mit dem gemeinsam, was LightFXP standardmäßig verwendet. Das Legacy-Backend (OpenSSL) kann ihn noch mit alten TLS-Versionen und Verfahren erreichen, die das, was über die Verbindung läuft, schlechter schützen.
encryption-kept = Die Entscheidung wird beim Server gespeichert: Serververwaltung, TLS, niedrigste Protokollversion.
encryption-once = Die Entscheidung gilt nur für diese Verbindung.
encryption-accept = Trotzdem verbinden
hostkey-title = Unbekannter Host-Schlüssel
hostkey-question = Der SFTP-Server { $host } hat einen Host-Schlüssel vorgelegt, der bisher nicht bekannt war.
hostkey-changed-title = Host-Schlüssel geändert
hostkey-changed-text = Der Host-Schlüssel von { $host } ist nicht der zuvor akzeptierte. Möglicherweise wird die Verbindung abgefangen, daher wurde nichts gesendet. Falls die Site ihren Schlüssel wirklich geändert hat, den alten in der Site-Verwaltung vergessen und erneut verbinden.
status-address-invalid = Ungültige Serveradresse: { $reason }

menu-queue-stop = Nach aktueller Übertragung anhalten
queue-kind-action = Aktion
queue-state-skipped = Übersprungen
queue-remove = Aus der Warteschlange entfernen
queue-move-top = Ganz nach oben
queue-move-up = Nach oben
queue-move-down = Nach unten
queue-move-bottom = Ganz nach unten
queue-open-source = Quellordner öffnen
queue-open-target = Zielordner öffnen
queue-reset = Erneut versuchen
queue-mark-failed = Als fehlgeschlagen markieren
queue-reset-all-failed = Alle fehlgeschlagenen erneut versuchen
queue-clear-failed = Alle fehlgeschlagenen entfernen
queue-confirm-remove =
    { $count ->
        [one] Diesen Eintrag aus der Warteschlange entfernen?
       *[other] { $count } Einträge aus der Warteschlange entfernen?
    }
queue-confirm-clear = Alles aus der Warteschlange entfernen?
ask-title = Datei existiert bereits
ask-question = { $name } ist am Ziel bereits vorhanden.
ask-source = Quelle: { $size }
ask-target = Ziel: { $size }
ask-timeout = Ohne Antwort wird nach { $seconds } s überschrieben.
ask-overwrite = Überschreiben
ask-resume = Fortsetzen
ask-rename = Alte Datei umbenennen
ask-skip = Überspringen

import-title = Aus FlashFXP importieren
import-folder = Datenordner von FlashFXP (der mit Sites.dat)
import-look = Ansehen
import-go = Importieren
import-found = Gefunden: { $sites } Server, { $quick } Schnellverbindungen, { $queues } Warteschlangen.
import-done = { $sites } Server importiert. { $passwords } Passwörter liegen jetzt im Tresor.
import-no-vault = { $passwords } Passwörter wurden nicht importiert: Der Tresor ist gesperrt oder existiert nicht. Entsperren und erneut importieren.
import-left-out = Ausgelassen: { $name } ({ $reason })
import-not-understood = { $file }: noch nicht verstandene und nicht importierte Einstellungen: { $names }
import-queue-saved = Warteschlange { $name } bei den Warteschlangen gespeichert.
import-warning = FlashFXP speichert Passwörter in einer Form, die jeder lesen kann. Sobald alles hier ist, die Kopie seiner Dateien löschen.

proxy-password-title = Proxy-Passwort
proxy-password-question = Der Proxy { $proxy } verlangt sein Passwort.

keys-title = Schlüsselverwaltung
keys-empty = Noch keine Schlüssel.
keys-locked = Schlüssel liegen im Tresor: Zum Verwalten entsperren oder anlegen.
keys-name = Name
keys-kind = Typ
keys-generate = Erzeugen
keys-import = Importieren
keys-file = Schlüsseldatei
keys-passphrase = Passphrase der Datei, falls vorhanden
keys-public = Öffentlicher Schlüssel: Diese Zeile in die autorisierten Schlüssel des Servers kopieren
keys-show-public = Öffentlichen Schlüssel anzeigen
keys-name-taken = Es gibt bereits einen Schlüssel mit diesem Namen.
keys-no-name = Der Schlüssel braucht einen Namen.
keys-done = Der Schlüssel { $name } liegt im Tresor.

commands-title = Eigene Befehle
commands-command = Befehl
commands-menu = Menü (Ebenen durch / getrennt)
commands-shortcut = Tastenkürzel
commands-add = Befehl hinzufügen
commands-unsupported = „{ $step }“ in einem eigenen Befehl ist noch nicht verfügbar.
commands-run = Ausführen

exit-title = LightFXP beenden?
exit-during-transfer = Eine Übertragung läuft: Beim Beenden wird sie abgebrochen.
exit-with-queue = In der Warteschlange sind noch Einträge.
exit-confirm = Beenden

## Server file search

search-title = Dateien auf dem Server suchen
search-site = Server: { $site }
search-name = Name
search-look-in = Suchen in
search-type = Typ
search-type-all = Dateien und Ordner
search-type-files = Dateien
search-type-folders = Ordner
search-size-least = Mindestgröße (KB)
search-size-most = Höchstgröße (KB)
search-depth = Tiefe (0 = unbegrenzt)
search-follow-links = Verknüpfungen zu Ordnern folgen
search-date = Geändert:
search-date-all = jederzeit
search-date-days = in den letzten Tagen:
search-date-months = in den letzten Monaten:
search-date-between = zwischen
search-date-from = vom
search-date-to = bis
search-start = Suchen
search-stop = Anhalten
search-looking = Suche in { $folder }
search-ended = { $found } gefunden in { $folders } Ordnern
search-ended-stopped = Angehalten: { $found } gefunden in { $folders } Ordnern
search-unreadable = { $count } Ordner konnten nicht aufgelistet werden
search-bad-number = Größen, Tiefe und Anzahlen müssen ganze Zahlen sein.
search-bad-date = Datumsangaben werden als JJJJ-MM-TT geschrieben.
search-no-site = Verbinden Sie zuerst ein Fenster mit einem Server.
search-go-to = Zum Ordner gehen
search-column-folder = Ordner

## Schedule of the queue

schedule-title = Warteschlange planen
schedule-about = Die Warteschlange startet zum angegebenen Zeitpunkt von selbst, sofern LightFXP dann läuft.
schedule-start = Starten am
schedule-at = um
schedule-on-complete = Wenn die Übertragung abgeschlossen ist
schedule-as-preferences = Wie in den Einstellungen
schedule-stop = Warteschlange anhalten, wenn sie nicht abgeschlossen ist bis zum
schedule-set = Planen
schedule-remove = Planung entfernen
schedule-in-force = Die Warteschlange startet am { $date } um { $time }
schedule-in-force-stop = und wird am { $date } um { $time } angehalten, wenn sie nicht fertig ist
schedule-none = Keine Planung: Die Warteschlange startet, wenn Sie sie starten.
schedule-bad-moment = Datumsangaben werden als JJJJ-MM-TT und Uhrzeiten als HH:MM geschrieben.
schedule-stop-before-start = Die Warteschlange kann nicht angehalten werden, bevor sie gestartet wurde.

## View and edit

action-view = Anzeigen
action-edit = Bearbeiten
menu-tools-edits = Dateien in Bearbeitung…
menu-tools-clipboard = Überwachung kopierter Adressen
clipboard-title = Adresse kopiert
clipboard-ask = Die Adresse einer Site wurde kopiert, und beide Fenster sind belegt. Das rechte Fenster mit dieser Adresse verbinden? Die Site, die es jetzt zeigt, wird verlassen.
clipboard-connect = Rechtes Fenster verbinden
clipboard-ignore = Ignorieren
clipboard-taken = Adresse kopiert: { $address }
clipboard-queued = Kopierte Adresse: { $name } zur Warteschlange hinzugefügt
clipboard-not-found = Kopierte Adresse: { $name } ist nicht vorhanden
edits-title = Dateien in Bearbeitung
edits-none = Keine Datei eines Servers ist zum Anzeigen oder Bearbeiten geöffnet.
edits-state-fetching = Wird geholt
edits-state-unchanged = Geöffnet
edits-state-changed = Hier geändert
edits-state-uploading = Wird hochgeladen
edits-state-uploaded = Hochgeladen
edits-state-failed = Fehlgeschlagen
edits-upload = Hochladen
edits-open = Öffnen
edits-forget = Vergessen
edits-history = Zuvor bearbeitet
edits-clear-history = Leeren
edits-changed-title = Datei geändert
edits-changed-question = { $name } wurde gespeichert. Auf { $site } hochladen?
edits-not-now = Nicht jetzt
edits-site-gone = Das Fenster zeigt { $site } nicht mehr: zum Hochladen erneut verbinden.
edits-open-failed = Konnte nicht geöffnet werden: { $reason }
text-read-only = Schreibgeschützt
text-not-text = Kein Text: so gut wie möglich angezeigt und hier nicht bearbeitbar.
text-too-large = Zu groß, um hier angezeigt zu werden.
text-unreadable = Die Datei konnte nicht gelesen werden.

## Space used on a server

menu-tools-space = Belegter Speicher auf dem Server…
space-title = Belegter Speicher auf dem Server
space-start-in = Beginnen in
space-calculate = Berechnen
space-total = { $files } Dateien in { $folders } Ordnern: { $size }
space-stopped = Vor dem Ende angehalten: Die Zahlen gelten für das bisher Gezählte.
space-files-here = (Dateien in diesem Ordner)
space-column-files = Dateien
space-column-folders = Ordner
space-no-folder = Geben Sie an, in welchem Ordner begonnen werden soll.
search-busy = Auf diesem Server läuft bereits eine Suche: Warten Sie, bis sie endet, oder halten Sie sie an.

## Queues kept as files

queue-restore-title = Warteschlange vom letzten Mal
queue-restore-question =
    { $count ->
        [one] Beim letzten Mal blieb ein Eintrag in der Warteschlange. Wiederherstellen?
       *[other] Beim letzten Mal blieben { $count } Einträge in der Warteschlange. Wiederherstellen?
    }
queue-restore-yes = Wiederherstellen
queue-restore-delete = Löschen
queue-restore-later = Nicht jetzt
queue-restore-delete-question = Die Warteschlange vom letzten Mal löschen? Das lässt sich nicht rückgängig machen.
queue-delete-saved-question = Die gespeicherte Warteschlange { $name } löschen? Das lässt sich nicht rückgängig machen.
queue-delete-saved-go = Löschen
queue-save-title = Warteschlange speichern
queue-save-name = Name
queue-save-empty = Die Warteschlange ist leer: Es gibt nichts zu speichern.
queue-save-no-folder = Dieses Profil wird nicht auf der Festplatte gehalten: Eine Warteschlange kann nirgends gespeichert werden.
queue-save-bad-name = Ein Name besteht aus Buchstaben, Ziffern, Leerzeichen, Punkten, Bindestrichen und Unterstrichen.
queue-saved =
    { $count ->
        [one] Ein Eintrag gespeichert als { $name }
       *[other] { $count } Einträge gespeichert als { $name }
    }
queue-load-title = Warteschlange laden
queue-load-none = Keine gespeicherten Warteschlangen.
queue-load-go = Laden

## End of the queue, and the welcome of a site

completion-title = Warteschlange abgeschlossen
completion-question = { $action } in { $seconds } Sekunden.
completion-now = Jetzt ausführen
login-message-title = Nachricht von { $site }
