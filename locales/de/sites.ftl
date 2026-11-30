# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Serververwaltung
sites-search-hint = Server suchen
sites-new-site = Neuer Server
sites-new-group = Neue Gruppe
sites-options-search-hint = Optionen suchen
sites-inherited = Geerbt von { $from }
sites-legacy-warning = Dieser Server verwendet eine veraltete Verschlüsselung, die nicht mehr als sicher gilt.

## Sections

sites-section-general = Allgemein
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Übertragung
sites-section-sftp = SFTP
sites-section-bookmarks = Lesezeichen

## General

sites-field-name = Servername
sites-field-connection-type = Verbindungsart
sites-conn-ftp = FTP (unverschlüsselt)
sites-conn-ftpes = FTP mit explizitem TLS (AUTH TLS)
sites-conn-ftps-implicit = FTP mit implizitem TLS
sites-conn-sftp = SFTP über SSH
sites-field-address = Adresse
sites-field-port = Port
sites-field-login-type = Anmeldeart
sites-login-normal = Normal
sites-login-anonymous = Anonym
sites-login-prompt = Nach Passwort fragen
sites-login-key = Mit Schlüssel
sites-field-user = Benutzername
sites-field-password = Passwort
sites-field-remote-path = Entfernter Pfad
sites-field-local-path = Lokaler Pfad
sites-field-notes = Notizen

## FTP

sites-field-list-command = Listenbefehl
sites-list-auto = Automatisch erkennen
sites-field-data-mode = Modus der Datenverbindung
sites-data-global = Globale Einstellung verwenden
sites-data-passive = Passiv (PASV)
sites-data-active = Aktiv (PORT)

## TLS

sites-field-secure-listing = Dateiliste verschlüsseln
sites-field-secure-transfers = Dateiübertragungen verschlüsseln
sites-field-secure-fxp = Übertragungen von Server zu Server verschlüsseln

## Transfer

sites-field-fxp-method = Methode von Server zu Server
sites-fxp-direct = Direkt (FXP)
sites-fxp-indirect = Indirekt (über diesen Computer)
sites-field-fxp-source-active = Als Quelle den aktiven Modus verwenden (PORT)
sites-field-fxp-target-passive = Als Ziel den passiven Modus verwenden (PASV)

## Site-Manager mit gespeicherten Sites und der Tresor

sites-conn-ftpes-ssl = FTP mit explizitem TLS (AUTH SSL)
sites-login-agent = Schlüssel im SSH-Agenten
sites-field-addresses-hint = Eine pro Zeile: Host oder Host:Port
sites-field-account = Konto
sites-section-connection = Verbindung
sites-global = Global ({ $value })
sites-custom = Eigener Wert
choice-yes = Ja
choice-no = Nein
sites-field-list-parameters = Listenparameter
sites-list-params-default = Keine
sites-list-params-hidden = Versteckte Dateien anzeigen (-al)
sites-list-params-custom = Eigene Parameter
sites-field-passive-address = Adresse im passiven Modus
sites-passive-auto = Automatisch erkennen
sites-passive-site = Immer die Adresse der Site
sites-passive-announced = Wie vom Server gemeldet
sites-field-appe = APPE zum Fortsetzen von Uploads verwenden
sites-field-use-feat = Server nach seinen Funktionen fragen (FEAT)
sites-field-pret = PRET vor Übertragungen senden
sites-pret-auto = Wenn der Server es braucht
sites-pret-always = Immer
sites-pret-never = Nie
sites-field-allow-clear-fxp = Unverschlüsseltes Site-to-Site erlauben, wenn Verschlüsselung unmöglich ist
sites-field-check-data-cert = Zertifikat der Datenverbindungen prüfen
sites-field-tls-min = Niedrigste TLS-Version
sites-field-certificates = Serverzertifikat
sites-certificates-count = { $count } akzeptiert
sites-certificates-reset = Vergessen
sites-field-host-keys = Host-Schlüssel
sites-field-private-key = Privater Schlüssel
sites-field-connect-timeout = Zeitlimit für den Verbindungsaufbau (Sekunden)
sites-field-retry-delay = Wartezeit zwischen Versuchen (Sekunden)
sites-field-retry-count = Anzahl der Wiederholungen
sites-field-bind-address = Lokale IP-Adresse verwenden
sites-delete = Löschen
sites-delete-confirm = Wirklich löschen?
sites-duplicate = Duplizieren
sites-none-selected = Wähle eine Site aus oder lege eine an.
sites-saved = Gespeichert.
sites-unsaved = Änderungen an { $name } speichern?
action-discard = Verwerfen
sites-group-note = Gruppe: ihre Optionen gelten für die enthaltenen Sites
sites-group-rename = Gruppenname
sites-error-name = Ein Name wird benötigt.
sites-error-address = Die Site braucht eine Adresse wie Host oder Host:Port.
sites-error-port = Der Port muss eine Zahl zwischen 1 und 65535 sein.
sites-error-duplicate = Dieser Name ist dort schon vergeben.
sites-error-storage = Speichern fehlgeschlagen: { $reason }
sites-password-locked = Tresor entsperren, um das Passwort zu sehen oder zu speichern
sites-password-no-vault = Tresor anlegen, um ein Passwort zu speichern
vault-create-title = Tresor anlegen
vault-unlock-title = Tresor entsperren
vault-explain = Passwörter werden unter einem Master-Passwort verschlüsselt aufbewahrt. Wird es vergessen, sind sie nicht wiederherstellbar.
vault-master-password = Master-Passwort
vault-repeat = Wiederholen
vault-create = Anlegen
vault-unlock = Entsperren
vault-mismatch = Die beiden Passwörter stimmen nicht überein.
vault-empty = Das Master-Passwort darf nicht leer sein.
vault-wrong = Falsches Master-Passwort.
password-title = Passwort erforderlich
password-question = Passwort für { $site }
vault-remember = Im Anmeldeinformationsspeicher des Systems merken
