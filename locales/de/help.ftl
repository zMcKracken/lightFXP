# Die Anleitung unter Hilfe: allgemeine Themen, dann eine Erklärung zu jeder Option
# der Einstellungen und der Server.

menu-help-guide = Anleitung
help-title = LightFXP-Anleitung
help-search = Anleitung durchsuchen
help-nothing-found = Nichts in der Anleitung entspricht der Suche.
help-topics = Themen
help-options = Optionen, Bereich für Bereich
help-site-options-note = Von diesen Werten geht jeder Server aus. In der Serververwaltung lässt sich jeder davon für einen einzelnen Server ändern; ein Server, der eine Option auf „Global“ belässt, richtet sich nach dem, was hier eingestellt ist.

## Allgemeine Themen

help-topic-start = Erste Schritte
help-topic-start-p1 = Das Programmfenster enthält zwei Dateifenster nebeneinander. Jedes Dateifenster zeigt entweder die Dateien dieses Computers oder die Dateien eines Servers. Darunter liegen die Warteschlange mit allem, was auf die Übertragung wartet, und das Statusfenster mit dem Dialog zwischen dem Programm und den Servern.
help-topic-start-p2 = Zum Verbinden geben Sie in der Leiste oben eine Adresse ein (zum Beispiel ftp://host, ftpes://host für FTP mit Verschlüsselung, ftps://host für implizites TLS, sftp://host) und drücken „Verbinden“. Server, die Sie häufig nutzen, werden in der Serververwaltung aufbewahrt, ihr Passwort in einem verschlüsselten Tresor. Jedes Dateifenster hat außerdem eine Schaltfläche „Verbinden“ mit den gespeicherten Servern, sodass jedes der beiden Dateifenster einen Server zeigen kann.
help-topic-start-p3 = Ein Doppelklick auf einen Ordner öffnet ihn; die Zeile ".." ganz oben führt zurück zum übergeordneten Ordner. Der Pfad des Dateifensters lässt sich auch eintippen. Die rechte Maustaste auf einer Datei öffnet das Menü mit allem, was sich mit ihr tun lässt. Ein Klick auf die Überschrift einer Spalte sortiert die Liste nach dieser Spalte; ein weiterer Klick kehrt die Reihenfolge um.

help-topic-transfers = Dateien übertragen
help-topic-transfers-p1 = Wählen Sie in einem Dateifenster Dateien oder Ordner aus und wählen Sie „Übertragen“: Die Auswahl gelangt in den Ordner, den das andere Dateifenster zeigt. Zwischen diesem Computer und einem Server ist das ein Upload oder ein Download; zwischen zwei Servern ist es eine Übertragung von Server zu Server. „Einreihen“ stellt sie in die Warteschlange, ohne die Übertragung zu starten.
help-topic-transfers-p2 = Eine Zeile lässt sich auch von einem Dateifenster ins andere ziehen, und Dateien können aus dem Dateimanager des Systems auf das Fenster gezogen werden. Was beim Ablegen oder bei einem Doppelklick geschieht, wird unter „Aktionen“ festgelegt.
help-topic-transfers-p3 = Ist eine Datei bereits vorhanden, entscheiden die Regeln für Dateiübertragungen: überschreiben, fortsetzen, überspringen oder nachfragen, je nach Größe und Datum der beiden Dateien. Eine fehlgeschlagene Übertragung wird so oft wiederholt, wie es die Einstellungen vorgeben.

help-topic-fxp = Übertragungen von Server zu Server (FXP)
help-topic-fxp-p1 = Mit einem Server in jedem Dateifenster gehen Dateien direkt von einem Server zum anderen, ohne den Weg über diesen Computer zu nehmen. Ein Server wartet auf die Verbindung, der andere baut sie auf; das Programm versucht die Anordnung, die die Serveroptionen verlangen, und, wenn sie abgelehnt wird, die umgekehrte.
help-topic-fxp-p2 = Die Daten zwischen den beiden Servern können verschlüsselt werden, wenn mindestens einer von ihnen als TLS-Client auftreten kann (SSCN oder CPSV, wie es glftpd, ProFTPD und DrFTPD können). Kann es keiner von beiden, wird die Übertragung abgelehnt, sofern der Server nicht erlaubt, dass sie unverschlüsselt erfolgt.
help-topic-fxp-p3 = Die Methode „Indirekt“ leitet die Daten stattdessen über diesen Computer: langsamer, aber sie funktioniert zwischen zwei beliebigen Servern, auch mit SFTP.

help-topic-queue = Die Warteschlange
help-topic-queue-p1 = Die Warteschlange wird von oben nach unten abgearbeitet, ein Eintrag nach dem anderen. Einträge lassen sich über ihr Menü verschieben, entfernen, erneut versuchen oder als fehlgeschlagen markieren. Die Warteschlange kann unter einem Namen gespeichert und wieder geladen werden, und sie bleibt von einem Programmlauf zum nächsten erhalten, wenn die Einstellungen es so vorgeben.
help-topic-queue-p2 = Warteschlange > Zeitplan legt Tag und Uhrzeit fest, zu denen die Warteschlange von selbst startet, und was geschehen soll, wenn sie abgearbeitet ist. Nach Abschluss einer Übertragung kann das Programm außerdem die Verbindung trennen, sich beenden oder den Computer in den Energiesparmodus versetzen oder ausschalten.

help-topic-tools = Werkzeuge
help-topic-tools-p1 = „Ordner vergleichen“ wählt in jedem Dateifenster aus, was im anderen fehlt. „Synchrones Navigieren“ lässt beide Dateifenster gemeinsam Ordner betreten und verlassen. „Dateien auf dem Server suchen“ sucht unterhalb eines Ordners auf einem Server nach Namen, Größen und Datumsangaben, und „Belegter Speicher auf dem Server“ rechnet zusammen, was ein Ordner enthält.
help-topic-tools-p2 = „Anzeigen“ und „Bearbeiten“ öffnen eine Datei eines Servers mit einem Programm dieses Computers; eine bearbeitete Datei wird zurückgesendet, wenn sie gespeichert wird. Das Menü „Befehle“ enthält Ihre eigenen Befehle, die an einen Server gesendet werden können, und die Eingabezeile für direkte Befehle unter dem Statusfenster sendet alles, was eingetippt wird.

help-topic-security = Passwörter und Verschlüsselung
help-topic-security-p1 = Passwörter, private Schlüssel und Proxy-Passwörter werden in einem Tresor aufbewahrt, der mit einem Master-Passwort verschlüsselt ist; in den Einstellungsdateien steht nichts Geheimes. Das Master-Passwort kann im Anmeldeinformationsspeicher des Systems aufbewahrt werden, damit es nicht bei jedem Start abgefragt wird.
help-topic-security-p2 = Unbekannte Zertifikate und SSH-Host-Schlüssel werden mit ihrem Fingerabdruck angezeigt und müssen einmal bestätigt werden; danach werden sie beim Server gespeichert. Ein Host-Schlüssel, der sich ändert, wird nie stillschweigend akzeptiert.
help-topic-security-p3 = Server, die nur alte Verschlüsselung anbieten (TLS 1.0 und 1.1 oder alte Chiffren), werden erst erreicht, nachdem Sie zugestimmt haben, und die Entscheidung wird beim Server gespeichert.

help-topic-settings = Einstellungen und Serveroptionen
help-topic-settings-p1 = Werkzeuge > Einstellungen enthält, was für das ganze Programm gilt. Jede Option lässt sich über das Suchfeld oben in diesem Fenster finden, und jeder Bereich kann auf seine ursprünglichen Werte zurückgesetzt werden.
help-topic-settings-p2 = Was die Verbindung zu einem Server betrifft, wird in der Serververwaltung für jeden Server einzeln festgelegt. Der Bereich „Standardwerte für Server“ der Einstellungen liefert die Werte, die ein Server verwendet, wenn er eine Option auf „Global“ belässt.
help-topic-settings-p3 = Der Rest dieser Anleitung erklärt jede Option in der Reihenfolge der Einstellungen.

## Bereiche

help-section-general = Grundlegendes: wer Sie für anonyme Server sind, wohin Downloads gehen, die Sprache und ob die Warteschlange zwischen den Programmläufen erhalten bleibt.
help-section-behaviour = Wie sich das Fenster verhält: was es beim Start und beim Verbinden tut, das Symbol im Infobereich und kleine Gewohnheiten der Tastatur.
help-section-actions = Was ein Doppelklick, die Eingabetaste und das Ziehen in jeder Liste bewirken und was geschieht, wenn die Adresse einer Datei an anderer Stelle auf dem Computer kopiert wird.
help-section-confirmations = Welche Aktionen eine Bestätigung verlangen, bevor sie ausgeführt werden.
help-section-updates = Ob und wie oft das Programm nach einer neueren Version sucht. Es gibt nur Bescheid: Von sich aus lädt es nie etwas herunter und ersetzt nichts.
help-section-logging = Was in Protokolldateien auf den Datenträger geschrieben wird, wohin und wie viel aufbewahrt wird.
help-section-sounds = Eine Klangdatei (WAV) für jedes Ereignis, das eintreten kann, während Sie nicht auf das Fenster schauen.
help-section-view_edit = Welche Programme die Dateien eines Servers zum Anzeigen und Bearbeiten öffnen und was geschieht, wenn eine bearbeitete Datei gespeichert wird.
help-section-connection = Netzwerkeinstellungen, die für jede Verbindung gelten, vor allem für den aktiven Modus (PORT), bei dem der Server eine Verbindung zurück zu diesem Computer aufbaut.
help-section-ident = Der kleine Ident-Dienst, den manche Server beim Verbinden abfragen, um einen Benutzernamen zu erfahren.
help-section-proxies = Proxyserver, über die Verbindungen laufen können, und derjenige, der verwendet wird, wenn ein Server keinen auswählt.
help-section-sftp = Die Verschlüsselungsalgorithmen, die SFTP-Servern angeboten werden.
help-section-transfer = Wie Übertragungen ablaufen: Text oder binär, Wiederholungen, was geschieht, wenn alles erledigt ist, Komprimierung und Geschwindigkeit.
help-section-filters = Welche Dateien ausgelassen werden, welche zuerst an die Reihe kommen, welche als Text gesendet und welche farbig angezeigt werden.
help-section-rules = Was geschieht, wenn eine zu übertragende Datei am Ziel bereits vorhanden ist, und wie mit fortgesetzten Übertragungen und dem Datum der Dateien umgegangen wird.
help-section-interface = Wie das Fenster aufgeteilt ist und welche seiner Teile angezeigt werden.
help-section-colours = Farben der Listen, des Statusfensters und des Fortschrittsbalkens. Ein leerer Wert belässt die Farbe des Designs.
help-section-file_browser = Wie die Dateilisten sortiert und dargestellt werden und wie lokal gelöscht wird.
help-section-fonts = Die Größe des Textes in jedem Teil des Fensters. Nur die angegebene Größe wird verwendet; die Schriftart ist die des Programms.
help-section-graph = Das Diagramm der Übertragungsgeschwindigkeit der letzten Minuten: wann es aktualisiert und wie es gezeichnet wird.
help-section-site = Was die Verbindung zu einem Server bestimmt: Dateiliste, Datenverbindungen, Keep-Alive, Verschlüsselung, Einzelheiten der Übertragung.

## Allgemein

help-general-anonymous_email = Die E-Mail-Adresse, die bei der anonymen Anmeldung an einem Server als Passwort gesendet wird. Server verlangen sie nur aus Gewohnheit; jede beliebige Adresse genügt.
help-general-status_line_limit = Wie viele Zeilen das Statusfenster behält. Ältere Zeilen werden verworfen, wenn die Grenze erreicht ist.
help-general-quick_connect_history = Wie viele in der Verbindungsleiste eingegebene Adressen gemerkt werden. Bei 0 wird keine gemerkt.
help-general-default_download_folder = Der Ordner dieses Computers, der beim Start des Programms angezeigt wird. Bleibt das Feld leer, wird Ihr persönlicher Ordner verwendet.
help-general-use_last_working_folder = In dem Ordner dieses Computers starten, der beim letzten Schließen des Programms angezeigt wurde, statt im Standard-Downloadordner.
help-general-restore_queue_dialog = Wenn beim letzten Programmlauf Einträge in der Warteschlange geblieben sind, beim Start fragen, ob sie wiederhergestellt werden sollen, statt sie ohne Nachfrage wiederherzustellen.
help-general-autosave_queue_on_change = Die Warteschlange bei jeder Änderung auf dem Datenträger speichern, damit nichts verloren geht, wenn das Programm oder der Computer unerwartet stehen bleibt.
help-general-autosave_queue_on_exit = Die Warteschlange beim Schließen des Programms speichern. Sind diese und die vorherige Option beide ausgeschaltet, bleibt die Warteschlange nicht von einem Programmlauf zum nächsten erhalten.
help-general-language = Die Sprache des Programms. Sie wechselt sofort, ohne Neustart.
help-general-unlock_from_keyring = Das Master-Passwort des Tresors im Anmeldeinformationsspeicher des Systems aufbewahren (dem Schlüsselbund unter Linux, Keychain unter macOS, Credential Manager unter Windows), damit sich der Tresor von selbst öffnet, wenn Sie angemeldet sind.

## Optionen

help-behaviour-minimize_to_tray = Wird das Fenster minimiert, verlässt es die Taskleiste und wird zu einem Symbol im Infobereich; ein Klick auf das Symbol holt es zurück. Unter Wayland kann ein Programm sein eigenes Fenster nicht verbergen: Dort bleibt das Symbol sichtbar, solange diese Option eingeschaltet ist, und ein Klick holt das Fenster in den Vordergrund. Hat der Desktop keinen Infobereich, geschieht nichts.
help-behaviour-tab_switches_lists = Die Tabulatortaste wechselt zwischen den beiden Dateilisten, wie in alten Versionen von FlashFXP, statt durch alle Bedienelemente des Fensters zu gehen.
help-behaviour-extended_tray_tooltip = Das Symbol im Infobereich zeigt außerdem an, was gerade übertragen wird, mit welcher Geschwindigkeit und wie viele Einträge in der Warteschlange warten.
help-behaviour-activate_on_connect = Das Fenster in den Vordergrund holen, wenn die Verbindung zu einem Server gelingt.
help-behaviour-popup_login_messages = Das, was ein Server bei der Anmeldung mitteilt (seine Begrüßungsmeldung), in einem eigenen Fenster anzeigen.
help-behaviour-open_site_manager_on_startup = Die Serververwaltung öffnen, sobald das Programm startet.
help-behaviour-start_with_transfer_status = Mit der Ansicht des Statusfensters starten, die nur Übertragungen und Fehler zeigt, statt mit dem gesamten Dialog mit den Servern.
help-behaviour-remember_last_site = Beim Öffnen der Serververwaltung den Server auswählen, mit dem zuletzt eine Verbindung bestand.
help-behaviour-enter_folder_after_create = Einen neu erstellten Ordner gleich öffnen.
help-behaviour-semicolon_separates_raw_commands = In der Eingabezeile für direkte Befehle trennt ein Semikolon mehrere Befehle, die nacheinander gesendet werden. Schalten Sie die Option aus, um Befehle zu senden, die ein Semikolon enthalten.
help-behaviour-quick_connect_in_history = Die in der Verbindungsleiste eingegebenen Adressen merken, damit sie erneut ausgewählt werden können.
help-behaviour-reveal_password = Das Passwort eines Servers im Klartext anzeigen, solange sein Feld in der Serververwaltung ausgewählt ist. Sonst bleibt es verborgen.
help-behaviour-screen_reader_caption = Den Namen des Servers im Titel des Fensters vor den Namen des Programms setzen; den Titel lesen Screenreader als Erstes vor.
help-behaviour-single_colour_icon = Das Symbol des Fensters immer gleich lassen. Ist die Option ausgeschaltet, trägt das Symbol einen Punkt, der anzeigt, was das Programm gerade tut: rot für offline, orange beim Verbinden, blau für verbunden, grün beim Übertragen. Nicht jedes System zeigt ihn an.

## Aktionen

help-actions-drag_drop = Was geschieht, wenn Dateien von einem Dateifenster ins andere gezogen werden: sofort übertragen, in die Warteschlange einreihen oder nichts.
help-actions-drag_from_system = Was mit Dateien geschieht, die aus dem Dateimanager des Systems auf das Fenster gezogen werden: in das Dateifenster übertragen, auf dem sie abgelegt werden, einreihen oder nichts.
help-actions-local_to_local = Was das Ziehen bewirkt, wenn beide Dateifenster Ordner dieses Computers zeigen: die Dateien verschieben oder kopieren.
help-actions-double_click_local = Was ein Doppelklick auf eine Datei dieses Computers bewirkt: öffnen, übertragen, einreihen, anzeigen oder bearbeiten. Ein Ordner wird immer geöffnet.
help-actions-double_click_remote = Was ein Doppelklick auf eine Datei eines Servers bewirkt: übertragen, einreihen, anzeigen oder bearbeiten, oder nichts. Ein Ordner wird immer geöffnet.
help-actions-double_click_queue = Was ein Doppelklick auf einen Eintrag der Warteschlange bewirkt, etwa seinen Quell- oder Zielordner in den Dateifenstern anzuzeigen.
help-actions-enter_local = Was die Eingabetaste mit der Datei tut, die in einer Liste dieses Computers ausgewählt ist.
help-actions-enter_remote = Was die Eingabetaste mit der Datei tut, die in einer Liste eines Servers ausgewählt ist.
help-actions-clipboard_monitor = Die Zwischenablage auf Adressen von Dateien auf einem Server überwachen (ftp://, ftpes://, ftps://, sftp://). Wird irgendwo auf dem Computer eine solche Adresse kopiert, verbindet sich das Programm, wechselt in den Ordner und reiht die Datei ein. Ein, aus oder so, wie es zuletzt mit dem Schalter im Menü „Werkzeuge“ eingestellt war. Die Zwischenablage wird nur gelesen, solange diese Option eingeschaltet ist.
help-actions-clipboard_auto_transfer = Die Übertragung einer kopierten Adresse sofort starten, statt sie nur in die Warteschlange einzureihen.

## Bestätigungen

help-confirmations-delete = Vor dem Löschen von Dateien oder Ordnern nachfragen.
help-confirmations-move_items = Vor dem Verschieben von Dateien oder Ordnern durch Ziehen nachfragen.
help-confirmations-clear_queue = Vor dem Leeren der Warteschlange nachfragen.
help-confirmations-delete_queue_items = Vor dem Entfernen von Einträgen aus der Warteschlange nachfragen.
help-confirmations-exit_with_queue = Vor dem Schließen des Programms nachfragen, wenn noch Einträge in der Warteschlange warten.
help-confirmations-exit_during_transfer = Vor dem Schließen des Programms nachfragen, wenn eine Übertragung läuft.
help-confirmations-save_site_changes = In der Serververwaltung fragen, ob ein geänderter Server gespeichert werden soll, bevor er verlassen wird. Ist die Option ausgeschaltet, werden Änderungen ohne Nachfrage gespeichert.
help-confirmations-delete_saved_queue = Vor dem Löschen einer gespeicherten Warteschlange aus der Liste der Warteschlangen nachfragen.

## Live-Update

help-updates-check_automatically = Von selbst nach einer neueren Version suchen. Ein Fenster erscheint nur, wenn es eine gibt; Hilfe > Nach Updates suchen fragt jederzeit nach.
help-updates-check_every_days = Wie viele Tage zwischen einer automatischen Suche und der nächsten vergehen, von 1 bis 30.
help-updates-channel = Welche Versionen zählen: nur stabile oder auch Beta-Versionen.
help-updates-web_proxy = Wie die Suche das Web erreicht: direkt, so wie das System eingerichtet ist (die üblichen Proxy-Variablen), oder über den unten angegebenen Proxy.
help-updates-web_proxy_address = Der Hostname oder die Adresse des Web-Proxys, der für die Suche verwendet wird.
help-updates-web_proxy_port = Der Port dieses Web-Proxys.
help-updates-web_proxy_user = Der Benutzername für diesen Web-Proxy, falls er einen verlangt.

## Protokollierung

help-logging-enabled = Protokolldateien auf den Datenträger schreiben. Solange dies ausgeschaltet ist, hat nichts von dem, was unten steht, eine Wirkung.
help-logging-session_folders = Jedem Programmlauf einen eigenen Ordner für seine Protokolle geben, statt immer an dieselben Dateien anzuhängen.
help-logging-keep_logs = Wie viele Protokolle auf dem Datenträger aufbewahrt werden; darüber hinaus werden die ältesten gelöscht. Bei 0 werden alle aufbewahrt.
help-logging-limit_megabytes = Wie groß ein Sitzungsprotokoll höchstens werden darf, in Megabyte. Bei 0 gibt es keine Grenze.
help-logging-folder = Wohin die Protokolle geschrieben werden. Bleibt das Feld leer, wird der Protokollordner neben den Einstellungen verwendet.
help-logging-session = Den Dialog mit den Servern protokollieren: gesendete Befehle und empfangene Antworten. Passwörter werden nie geschrieben.
help-logging-uploads = Ein Protokoll der Uploads führen.
help-logging-downloads = Ein Protokoll der Downloads führen.
help-logging-site_to_site = Ein Protokoll der Übertragungen von Server zu Server führen.
help-logging-successful = In den Übertragungsprotokollen die Dateien festhalten, die übertragen wurden.
help-logging-failed = In den Übertragungsprotokollen die Dateien festhalten, deren Übertragung fehlgeschlagen ist, mit dem Grund.
help-logging-skipped = In den Übertragungsprotokollen die Dateien festhalten, die übersprungen wurden, mit dem Grund.
help-logging-summary = Am Ende jeder Warteschlange eine Zeile schreiben, die angibt, wie viele Dateien übertragen wurden, fehlgeschlagen sind und übersprungen wurden.

## Klangereignisse

help-sounds-enabled = Die unten gewählten Klänge abspielen. Ist dies ausgeschaltet, bleibt das Programm stumm, gleich welche Dateien eingestellt sind.
help-sounds-connect = Die WAV-Datei, die abgespielt wird, wenn sich ein Dateifenster mit einem Server verbindet. Leer für keinen Klang.
help-sounds-disconnect = Die WAV-Datei, die abgespielt wird, wenn ein Dateifenster die Verbindung zu einem Server trennt, weil Sie es verlangt haben.
help-sounds-connection_lost = Die WAV-Datei, die abgespielt wird, wenn festgestellt wird, dass eine Verbindung nicht mehr besteht.
help-sounds-queue_complete = Die WAV-Datei, die abgespielt wird, wenn die Warteschlange ihr Ende erreicht.
help-sounds-error = Die WAV-Datei, die abgespielt wird, wenn etwas nicht ausgeführt werden kann.
help-sounds-file_exists = Die WAV-Datei, die abgespielt wird, wenn eine zu übertragende Datei bereits vorhanden ist und Sie gefragt werden, was geschehen soll.
help-sounds-keep_alive_sent = Die WAV-Datei, die jedes Mal abgespielt wird, wenn ein Keep-Alive an einen Server gesendet wird.
help-sounds-transfer_error = Die WAV-Datei, die abgespielt wird, wenn ein Eintrag der Warteschlange fehlschlägt.
help-sounds-schedule_start = Die WAV-Datei, die abgespielt wird, wenn eine geplante Warteschlange startet.
help-sounds-schedule_end = Die WAV-Datei, die abgespielt wird, wenn eine geplante Warteschlange angehalten wird, weil ihre Zeit abgelaufen ist.
help-sounds-search_completed = Die WAV-Datei, die abgespielt wird, wenn eine Suche auf einem Server endet.
help-sounds-space_calculated = Die WAV-Datei, die abgespielt wird, wenn der belegte Speicher auf einem Server zusammengerechnet ist.
help-sounds-edit_uploaded = Die WAV-Datei, die abgespielt wird, wenn eine hier bearbeitete Datei an ihren Server zurückgesendet wurde.

## Dateien anzeigen und bearbeiten

help-view_edit-viewer = Das Programm, das eine Datei zum Anzeigen öffnet. Bleibt das Feld leer, wird das Programm verwendet, das das System der Datei zuordnet; "internal" verwendet das eingebaute Textfenster; alles andere ist ein auszuführendes Programm, wobei %f für die Datei steht.
help-view_edit-editor = Das Programm, das eine Datei zum Bearbeiten öffnet; es wird auf dieselbe Weise gewählt wie der Betrachter.
help-view_edit-on_save = Was geschieht, wenn eine Datei eines Servers, die gerade bearbeitet wird, von ihrem Editor gespeichert wird: sofort hochladen, erst nachfragen oder nur als geändert markieren.
help-view_edit-show_active_edits = Die Liste der Dateien in Bearbeitung öffnen, sobald eine Datei zum Bearbeiten geöffnet wird.
help-view_edit-remember_history = Die Dateien von Servern merken, die zuletzt bearbeitet wurden, damit sie aus der Liste wieder geöffnet werden können.
help-view_edit-backup_before_upload = Wenn eine bearbeitete Datei zum ersten Mal zurückgesendet wird, auf dem Server eine Kopie des Originals unter einem anderen Namen behalten.
help-view_edit-temporary_folder = Wo die Dateien von Servern liegen, während sie angezeigt oder bearbeitet werden. Bleibt das Feld leer, wird der temporäre Ordner des Systems verwendet. Die Kopien werden entfernt, wenn das Programm geschlossen wird.

## Verbindung

help-connection-quality_of_service = Die Pakete jeder Verbindung als Massendaten kennzeichnen, damit Router, die darauf achten, interaktivem Verkehr (Anrufe, Spiele) den Vortritt lassen können.
help-connection-limit_active_ports = Im aktiven Modus nur auf Ports des unten angegebenen Bereichs lauschen. Nötig, wenn eine Firewall oder ein Router nur bestimmte Ports an diesen Computer weiterleitet.
help-connection-active_port_minimum = Der niedrigste Port, der für den aktiven Modus verwendet wird, wenn der Bereich begrenzt ist.
help-connection-active_port_maximum = Der höchste Port, der für den aktiven Modus verwendet wird, wenn der Bereich begrenzt ist.
help-connection-active_address = Die Adresse, die Servern im aktiven Modus mitgeteilt wird, anstelle der Adresse dieses Computers. Gewöhnlich die öffentliche Adresse Ihres Routers, wenn dieser Computer hinter einem Router steht.
help-connection-active_address_only_when_needed = Diese Adresse nur für Verbindungen verwenden, die ein Router nicht von selbst korrigieren kann: verschlüsselte und solche zu einem anderen Port als 21. Unverschlüsselte Verbindungen zu Port 21 werden gewöhnlich vom Router umgeschrieben.
help-connection-listing_cache_megabytes = Wie viel Arbeitsspeicher die Dateilisten bereits besuchter Ordner belegen dürfen. Ist er voll, werden die ältesten vergessen.

## Ident

help-ident-enabled = Ident-Anfragen auf diesem Computer beantworten. Manche Server fragen dort nach, wer sich verbindet, und warten oder lehnen ab, wenn keine Antwort kommt.
help-ident-only_while_connecting = Nur antworten, während eine Verbindung aufgebaut wird, und die übrige Zeit geschlossen bleiben.
help-ident-user = Der Benutzername, der in der Antwort genannt wird.
help-ident-system = Der Name des Betriebssystems, der in der Antwort genannt wird, gewöhnlich UNIX.
help-ident-port = Der Port, auf dem der Dienst lauscht. Der Standardport ist 113, den auf vielen Systemen nur ein Administrator öffnen darf.

## Proxy

help-proxies-profiles = Die Proxyserver, über die Verbindungen laufen können: SOCKS 4, 4a und 5, HTTP CONNECT und die FTP-Proxytypen von FlashFXP. Ihre Passwörter werden im Tresor aufbewahrt.
help-proxies-default_profile = Der Proxy für Adressen, die in der Verbindungsleiste eingegeben werden, und für Server, die die Wahl den Einstellungen überlassen. „Keine“ verbindet direkt.

## SFTP-Verschlüsselung

help-sftp-ciphers = Die Chiffren, die SFTP-Servern angeboten werden, in bevorzugter Reihenfolge. Namen, die das Programm nicht kennt, werden ignoriert; bei einer leeren Liste gelten die Standardwerte.
help-sftp-macs = Die Integritätsalgorithmen (MACs), die SFTP-Servern angeboten werden, in bevorzugter Reihenfolge.
help-sftp-no_compression_on_local_network = SFTP-Verbindungen zu Servern im lokalen Netzwerk nicht komprimieren; dort kostet die Komprimierung nur Zeit.

## Übertragung

help-transfer-mode = Wie Dateien gesendet werden: „Binär“ sendet sie Byte für Byte, „ASCII“ wandelt die Zeilenenden von Textdateien um, „Automatisch“ wählt ASCII für die unter „Filter“ aufgeführten Dateinamen und binär für alles andere.
help-transfer-smart_mode = Lehnt ein Server im Modus „Automatisch“ eine Textübertragung ab, wird die Datei erneut im Binärmodus gesendet, und diese Verbindung bleibt im Binärmodus.
help-transfer-on_complete = Was das Programm tut, wenn die Warteschlange abgearbeitet ist: nichts, die Verbindung trennen, sich beenden oder den Computer in den Energiesparmodus oder den Ruhezustand versetzen, den Benutzer abmelden oder den Computer herunterfahren.
help-transfer-retry_failed_before_completing = Vor dem Ausführen dieser Aktion den fehlgeschlagenen Übertragungen einen weiteren Versuch geben.
help-transfer-confirm_completion_action = Vor dem Ausführen dieser Aktion einen Countdown anzeigen, damit sie abgebrochen werden kann.
help-transfer-retry_at_bottom = Eine fehlgeschlagene Übertragung wandert ans Ende der Warteschlange, bevor sie wiederholt wird, damit die anderen nicht aufgehalten werden.
help-transfer-retry_uploads = Wie oft ein fehlgeschlagener Upload noch einmal versucht wird. Bei 0 wird nicht wiederholt.
help-transfer-retry_downloads = Wie oft ein fehlgeschlagener Download noch einmal versucht wird. Bei 0 wird nicht wiederholt.
help-transfer-retry_site_to_site = Wie oft eine fehlgeschlagene Übertragung von Server zu Server noch einmal versucht wird. Bei 0 wird nicht wiederholt.
help-transfer-check_free_space = Vor einem Download prüfen, ob auf dem Datenträger Platz für die Datei ist, und ihn nicht starten, wenn der Platz fehlt.
help-transfer-flash_on_complete = Das Fenster in der Taskleiste auf sich aufmerksam machen lassen, wenn die Warteschlange abgearbeitet ist.
help-transfer-remove_empty_folder_on_failure = Wenn alle Uploads in einen neuen Ordner fehlgeschlagen sind, den Ordner entfernen, der für sie angelegt wurde und leer geblieben ist.
help-transfer-follow_symbolic_links = Beim Übertragen eines Ordners auch in die Ordner gehen, auf die Links zeigen. Ist die Option ausgeschaltet, werden Links ausgelassen.
help-transfer-close_unused_connections = Solange ein Eintrag nur einen der beiden verbundenen Server braucht, die Verbindung zum anderen schließen. Sie wird bei Bedarf wieder geöffnet.
help-transfer-remove_failed_from_queue = Fehlgeschlagene Übertragungen aus der Warteschlange nehmen, statt sie dort als fehlgeschlagen markiert zu belassen.
help-transfer-stalled_seconds = Fließen so viele Sekunden lang keine Daten, wird die Übertragung angehalten und an der erreichten Stelle neu gestartet. Bei 0 wird unbegrenzt gewartet.
help-transfer-no_mode_z_on_local_network = Übertragungen mit Servern im lokalen Netzwerk nicht komprimieren.
help-transfer-mode_z_level = Wie stark Daten in MODE Z komprimiert werden, von 1 (am schnellsten) bis 9 (am kleinsten).
help-transfer-no_speed_limit_on_local_network = Die Geschwindigkeitsbegrenzungen nicht auf Server im lokalen Netzwerk anwenden.
help-transfer-disk_buffer_kilobytes = Wie viel von einem Download im Arbeitsspeicher gesammelt wird, bevor es auf den Datenträger geschrieben wird, von 32 bis 2048 KB. Bei größeren Werten wird seltener geschrieben.
help-transfer-measure_local_folders = Die Größe eines Ordners dieses Computers zusammenrechnen, während er in der Warteschlange wartet, damit die Warteschlange anzeigen kann, wie viel zu senden ist, bevor der Ordner geöffnet wird.
help-transfer-run_after_transfer = Ein Programm, das nach jeder übertragenen Datei gestartet wird. Bleibt das Feld leer, wird nichts gestartet.
help-transfer-run_after_transfer_arguments = Was diesem Programm übergeben wird; %f steht für die übertragene Datei.
help-transfer-caption_transfer = Der Titel des Fensters, während eine Datei hoch- oder heruntergeladen wird. Er kann Variablen enthalten, etwa den Dateinamen, den erledigten Prozentsatz und die Geschwindigkeit.
help-transfer-caption_site_to_site = Der Titel des Fensters während einer Übertragung von Server zu Server.

## Filter

help-filters-ascii = Die Dateinamen (mit Platzhaltern, etwa *.txt), die der Modus „Automatisch“ als Text sendet.
help-filters-skiplist = Namen, die nie übertragen werden: Dateien, Ordner oder beides, mit Platzhaltern. In den Listen erscheinen sie in der Farbe übersprungener Elemente.
help-filters-skiplist_enabled = Die Überspringliste anwenden. Ist die Option ausgeschaltet, wird nichts wegen seines Namens übersprungen.
help-filters-skip_empty_files = Dateien mit 0 Byte nicht übertragen.
help-filters-skip_empty_folders = Ordner, die nichts enthalten, am Ziel nicht anlegen.
help-filters-skipped_colour = Die Farbe, in der die Listen anzeigen, was die Überspringliste auslässt.
help-filters-skip_when = Wann die Überspringliste gilt: für das, was in übertragenen Ordnern gefunden wird, für das, was Sie von Hand auswählen, oder für beides.
help-filters-priority = Namen, die vor dem Rest ihres Ordners übertragen werden, in dieser Reihenfolge: zum Beispiel zuerst *.sfv und *.nfo.
help-filters-highlights = Namen, die in den Listen in einer eigenen Farbe angezeigt werden, mit Platzhaltern.
help-filters-highlights_enabled = Die Hervorhebungen anwenden.
help-filters-selective = Benannte Sätze von Dateimasken. Eine Übertragung kann auf einen Satz beschränkt werden, sodass nur passende Dateien gesendet werden.

## Regeln für Dateiübertragungen

help-rules-rules = Was geschieht, wenn eine Datei am Ziel bereits vorhanden ist. Jede Regel vergleicht Größe und Datum der beiden Dateien für eine Art von Übertragung und legt fest: überschreiben, fortsetzen, überspringen oder nachfragen. Angewendet wird die erste Regel, die zutrifft.
help-rules-no_match = Was geschieht, wenn keine Regel zutrifft.
help-rules-on_error = Was mit einer Datei geschieht, deren Übertragung fehlschlägt: erneut versuchen, überspringen oder nachfragen.
help-rules-ask_timeout_seconds = Fragt das Programm, was mit einer vorhandenen Datei geschehen soll, und antwortet innerhalb dieser Anzahl von Sekunden niemand, wird die Datei überschrieben. Bei 0 wird auf eine Antwort gewartet.
help-rules-rollback_kb = Beim Fortsetzen eines Downloads so viele Kilobyte zurückgehen und sie erneut holen, für den Fall, dass das Ende der unvollständigen Datei beschädigt ist.
help-rules-resume_binary_only = Nur Dateien fortsetzen, die im Binärmodus übertragen werden. Textdateien werden von Anfang an neu gesendet, weil ihre Größe von System zu System verschieden ist.
help-rules-request_size_and_date = Vor jeder Übertragung den Server nach der genauen Größe und dem Datum der Datei fragen, statt der Dateiliste zu vertrauen.
help-rules-preserve_date_upload = Hochgeladenen Dateien das Datum geben, das sie auf diesem Computer haben, sofern der Server es zulässt.
help-rules-preserve_date_download = Heruntergeladenen Dateien das Datum geben, das sie auf dem Server haben.
help-rules-preserve_date_site_to_site = Nach einer Übertragung von Server zu Server der Datei das Datum geben, das sie auf dem Quellserver hat, sofern das Ziel es zulässt.

## Oberfläche

help-interface-theme = Dunkel, hell oder das Design, das das System verwendet.
help-interface-panes = Die beiden Dateifenster nebeneinander oder übereinander.
help-interface-queue_and_status = Die Warteschlange und das Statusfenster nebeneinander oder übereinander.
help-interface-folder_tree = Der Ordnerbaum neben der Dateiliste oder über ihr.
help-interface-queue_position = Die Warteschlange und das Statusfenster unter den Dateifenstern oder über ihnen.
help-interface-graph_position = Wo das Übertragungsdiagramm gezeichnet wird: am unteren Rand des Fensters, unter dem Statusfenster oder unter der Warteschlange.
help-interface-list_style = Wie die Dateilisten dargestellt werden: Details mit allen Spalten, nur Namen oder große Symbole mit höheren Zeilen.
help-interface-break_menu_at = Wie viele Server das Menü „Verbinden“ eines Dateifensters auflistet, bevor der Rest unter „Weitere“ erscheint.
help-interface-speed_format = Die Einheit, in der Geschwindigkeiten angezeigt werden, oder „Automatisch“, um die passende zu wählen.
help-interface-size_format = Die Einheit, in der Größen angezeigt werden, oder „Automatisch“, um die passende zu wählen.
help-interface-show_left_tree = Den Ordnerbaum des linken Dateifensters anzeigen.
help-interface-show_right_tree = Den Ordnerbaum des rechten Dateifensters anzeigen.
help-interface-show_status = Das Statusfenster anzeigen.
help-interface-show_queue = Die Warteschlange anzeigen.
help-interface-show_raw_command_line = Die Zeile unter dem Statusfenster anzeigen, in der Befehle eingetippt und an einen Server gesendet werden können.
help-interface-show_graph = Das Übertragungsdiagramm anzeigen.
help-interface-log_timestamps = Jeder Zeile des Statusfensters die Uhrzeit voranstellen.
help-interface-log_side_tags = Jeder Zeile des Statusfensters eine Kennung voranstellen, die angibt, zu welchem Dateifenster sie gehört: [L] oder [R].

## Farben

help-colours-list_text = Die Farbe der Namen in den Dateilisten.
help-colours-list_background = Der Hintergrund der Dateilisten.
help-colours-list_background_offline = Der Hintergrund eines Dateifensters, das nicht verbunden ist.
help-colours-bar_active = Die Farbe des Titels des aktiven Dateifensters.
help-colours-bar_normal = Die Farbe des Titels des anderen Dateifensters.
help-colours-log_command = Im Statusfenster: die gesendeten Befehle.
help-colours-log_reply_left = Im Statusfenster: die Antworten des Servers im linken Dateifenster.
help-colours-log_reply_right = Im Statusfenster: die Antworten des Servers im rechten Dateifenster.
help-colours-log_error = Im Statusfenster: Fehler.
help-colours-log_info = Im Statusfenster: die Hinweise des Programms.
help-colours-log_queue_completed = Im Statusfenster: die Zeile, die meldet, dass eine Warteschlange abgeschlossen ist.
help-colours-log_url = Im Statusfenster: Adressen.
help-colours-log_background = Der Hintergrund des Statusfensters.
help-colours-progress_existing = Im Fortschrittsbalken: der Teil, den eine fortgesetzte Datei bereits hatte.
help-colours-progress_new = Im Fortschrittsbalken: der jetzt übertragene Teil.
help-colours-progress_blend = Die Farbe des Fortschrittsbalkens mit der des Designs mischen, damit er nicht zu sehr hervorsticht.

## Dateibrowser

help-file_browser-sort_local = Die Spalte, nach der die Listen dieses Computers beim Öffnen sortiert sind.
help-file_browser-sort_local_descending = Die Listen dieses Computers vom letzten zum ersten Eintrag sortieren.
help-file_browser-sort_remote = Die Spalte, nach der die Listen von Servern beim Öffnen sortiert sind.
help-file_browser-sort_remote_descending = Die Listen von Servern vom letzten zum ersten Eintrag sortieren.
help-file_browser-autosize_file_columns = Die Spalten der Dateilisten so breit machen wie ihren Inhalt. Ist die Option ausgeschaltet, behalten sie die Breite, die Sie ihnen geben.
help-file_browser-autosize_queue_columns = Die Spalten der Warteschlange so breit machen wie ihren Inhalt.
help-file_browser-folders_first = Ordner vor Dateien anzeigen, unabhängig von der Sortierung.
help-file_browser-links_after_folders = Links auf Ordner direkt nach den Ordnern anzeigen statt zwischen den Dateien.
help-file_browser-full_row_select = Die ganze Zeile der Auswahl markieren, nicht nur den Namen.
help-file_browser-grid_lines = Unter jeder Zeile der Listen eine Linie zeichnen.
help-file_browser-tree_auto_expand = Im Ordnerbaum klappt ein Ordner, in den Sie wechseln, auf und zeigt die Ordner darin.
help-file_browser-tree_double_click = Im Ordnerbaum wählt ein Klick einen Ordner nur aus, und ein Doppelklick wechselt hinein. Ist die Option ausgeschaltet, wechselt schon ein Klick dorthin.
help-file_browser-show_hidden_local = Die versteckten Dateien und Ordner dieses Computers anzeigen. Auch im Menü der rechten Maustaste.
help-file_browser-show_hidden_remote = Auf Servern die Dateien anzeigen, deren Name mit einem Punkt beginnt. Auch im Menü der rechten Maustaste.
help-file_browser-folders_in_selection_size = Unter jeder Liste die Größe der ausgewählten Ordner in die Summe der Auswahl einrechnen (die Größe, die die Dateiliste für den Ordner selbst angibt, nicht für seinen Inhalt).
help-file_browser-delete_to_bin = Was in einem Dateifenster dieses Computers gelöscht wird, kommt in den Papierkorb des Systems, statt endgültig entfernt zu werden.

## Schriftarten

help-fonts-application = Die Textgröße von Menüs, Schaltflächen und Fenstern.
help-fonts-file_list = Die Textgröße der Dateilisten und der Ordnerbäume.
help-fonts-status = Die Textgröße des Statusfensters.
help-fonts-queue = Die Textgröße der Warteschlange.
help-fonts-graph = Die Größe der Zahlen im Diagramm.

## Diagramm

help-graph-clear_on_connect = Das Diagramm bei jeder Verbindung mit einem Server neu beginnen.
help-graph-monitor = Wann die Geschwindigkeit gemessen wird, einmal pro Sekunde: ständig, nur während einer Übertragung oder nur, solange eine Verbindung besteht.
help-graph-scale = Wo die Zahlen der Skala stehen: links, rechts, auf beiden Seiten oder nirgends.
help-graph-no_hint = Die Geschwindigkeit unter dem Mauszeiger nicht anzeigen, wenn er über das Diagramm fährt.
help-graph-grid = Die Linien quer durch das Diagramm: keine, durchgehend oder gepunktet.
help-graph-kind = Wie die Geschwindigkeit gezeichnet wird: als Linie, als gefüllte Fläche oder als gefüllte Fläche mit Schatten.
help-graph-maximum_kbps = Die Geschwindigkeit, für die der obere Rand des Diagramms steht. Bei 0 wählt das Diagramm einen runden Wert über dem höchsten Messwert.
help-graph-colour_transfer = Die Farbe der Linie oder der Fläche der Geschwindigkeit.
help-graph-colour_text = Die Farbe der Zahlen.
help-graph-colour_grid = Die Farbe der Gitterlinien.
help-graph-colour_border = Die Farbe des Rahmens.
help-graph-colour_graph_background = Der Hintergrund der Zeichenfläche selbst.
help-graph-colour_background = Der Hintergrund um die Zeichenfläche herum.

## Standardwerte für Server

help-site-list_command = Der Befehl, der einen Server nach dem Inhalt eines Ordners fragt. „Automatisch“ wählt das Beste, was der Server bietet: MLSD, wo es vorhanden ist, STAT -L bei glftpd (keine Datenverbindung nötig), sonst LIST.
help-site-list_parameters = Was dem Befehl LIST angehängt wird, etwa -al, um versteckte Dateien zu sehen. Manche Server ignorieren es oder lehnen es ab.
help-site-cache_directories = Die Dateiliste der auf einem Server bereits besuchten Ordner merken, damit bei der Rückkehr in einen davon der Server nicht erneut gefragt wird. „Aktualisieren“ fragt immer nach.
help-site-cache_refresh_on_transfer = Kommt eine Datei in einem Ordner an, den ein Dateifenster gerade zeigt, diesen Ordner sofort neu auflisten.
help-site-cache_expiry_minutes = Wie lange einer gemerkten Dateiliste vertraut wird. Bei 0 bleibt sie bis zum Ende der Verbindung erhalten.
help-site-character_encoding = Wie die Dateinamen des Servers gelesen werden: UTF-8, die lokale 8-Bit-Kodierung oder „Automatisch“, das beim Server UTF-8 anfordert, wenn er es anbietet.
help-site-use_feat = Den Server nach der Anmeldung fragen, was er kann (FEAT). Schalten Sie dies nur für Server aus, die an diesem Befehl scheitern.
help-site-data_mode = Wie Datenverbindungen aufgebaut werden. Passiv: Dieser Computer verbindet sich mit dem Server, was hinter den meisten Routern funktioniert. Aktiv: Der Server baut eine Verbindung zurück zu diesem Computer auf.
help-site-passive_address = An welche Adresse passive Verbindungen gehen: an die vom Server gemeldete, an die Adresse des Servers selbst oder „Automatisch“, das die Adresse des Servers verwendet, wenn der Server eine meldet, die von hier aus nicht erreichbar ist.
help-site-use_active_address = Im aktiven Modus diesem Server die unter „Verbindung“ eingestellte Adresse mitteilen statt der Adresse dieses Computers.
help-site-resume_support = Ob unterbrochene Übertragungen auf diesem Server fortgesetzt werden können. „Automatisch“ ermittelt es beim Server.
help-site-resume_uploads_with_appe = Einen unterbrochenen Upload mit dem Befehl APPE fortsetzen, der an die Datei anhängt, statt mit REST und STOR. Für Server, die REST bei Uploads nicht annehmen.
help-site-pret = Jede Übertragung mit PRET ankündigen, bevor eine Datenverbindung angefordert wird. Server mit getrennten Übertragungsrechnern wie DrFTPD brauchen das; „Automatisch“ sendet es, wo der Server es anbietet.
help-site-mode_z_list = Dateilisten komprimieren (MODE Z), wenn der Server es kann.
help-site-mode_z_upload = Uploads komprimieren, wenn der Server es kann.
help-site-mode_z_download = Downloads komprimieren, wenn der Server es kann.
help-site-mode_z_site_to_site = Übertragungen von Server zu Server komprimieren, wenn beide Server es können.
help-site-connect_timeout_seconds = Wie lange auf die Antwort des Servers gewartet wird, bevor der Verbindungsversuch aufgegeben wird.
help-site-retry_delay_seconds = Wie lange gewartet wird, bevor erneut versucht wird, eine Verbindung aufzubauen.
help-site-retry_count = Wie oft eine fehlgeschlagene Verbindung noch einmal versucht wird. Bei 0 wird nach dem ersten Fehlschlag aufgegeben.
help-site-bind_address = Die Adresse dieses Computers, von der Verbindungen ausgehen, wenn er mehrere hat. Bleibt das Feld leer, wählt das System.
help-site-ident_user = Der Benutzername, den der Ident-Dienst diesem Server nennt, anstelle desjenigen aus den Einstellungen.
help-site-send_buffer = Die Größe des Sendepuffers des Systems für Verbindungen zu diesem Server. Der Standardwert belässt die Größe, die das System vorgibt.
help-site-receive_buffer = Die Größe des Empfangspuffers des Systems für Verbindungen zu diesem Server. Der Standardwert belässt die Größe, die das System vorgibt.
help-site-keep_alive = Solange eine Verbindung untätig ist, dem Server hin und wieder einen Befehl senden, damit er Sie nicht wegen Inaktivität trennt.
help-site-keep_alive_command = Der Befehl, der gesendet wird, um verbunden zu bleiben: NOOP, PWD, eine Dateiliste oder ein Ordnerwechsel.
help-site-keep_alive_interval_seconds = Wie viele Sekunden zwischen einem Keep-Alive und dem nächsten vergehen.
help-site-keep_alive_stop_after_minutes = Nach so vielen Minuten ohne Aktivität keine Keep-Alives mehr senden und den Server die Verbindung trennen lassen. Bei 0 wird nie aufgehört.
help-site-noop_during_transfer = Während eine Datei übertragen wird, NOOP auf der Befehlsverbindung senden, für Router, die eine Verbindung schließen, die bei langen Übertragungen still bleibt. Nicht empfohlen: Einige Server kommen damit schlecht zurecht.
help-site-noop_during_transfer_interval_seconds = Wie viele Sekunden zwischen diesen NOOP-Befehlen vergehen.
help-site-secure_listing = Die Datenverbindung der Dateilisten verschlüsseln, wenn die Verbindung zum Server verschlüsselt ist.
help-site-secure_transfers = Die Datenverbindung von Uploads und Downloads verschlüsseln, wenn die Verbindung zum Server verschlüsselt ist.
help-site-secure_site_to_site = Die Daten verschlüsseln, die zwischen zwei Servern übertragen werden.
help-site-allow_clear_site_to_site = Wenn keiner von zwei Servern eine Übertragung von Server zu Server verschlüsseln kann, die Daten unverschlüsselt senden, statt die Übertragung abzulehnen.
help-site-check_data_certificate = Prüfen, ob das Zertifikat jeder Datenverbindung das des Servers ist. Schalten Sie dies nur für Server aus, die für Daten ein anderes Zertifikat verwenden.
help-site-clear_command_channel = Nach der verschlüsselten Anmeldung Befehle wieder unverschlüsselt senden (CCC), damit ein Router dazwischen lesen kann, wohin Datenverbindungen gehen. Die Anmeldung und die Daten bleiben verschlüsselt. Bei einem Server, der ablehnt, bleibt alles verschlüsselt.
help-site-tls_ciphers = Eine Liste von Chiffren in der Schreibweise von OpenSSL, für alte Server, die bestimmte Chiffren brauchen. Ist sie gesetzt, verwendet der Server die Legacy-TLS-Unterstützung.
help-site-tls_minimum_version = Die älteste TLS-Version, die von diesem Server akzeptiert wird. Versionen vor 1.2 sind nicht mehr sicher und verwenden die Legacy-TLS-Unterstützung.
help-site-download_limit_kbps = Wie schnell Downloads von diesem Server höchstens sein dürfen, in KB pro Sekunde. Bei 0 gibt es keine Grenze.
help-site-upload_limit_kbps = Wie schnell Uploads zu diesem Server höchstens sein dürfen, in KB pro Sekunde. Bei 0 gibt es keine Grenze.
help-site-case_conversion_upload = Die Groß- und Kleinschreibung der Dateinamen beim Upload ändern: alles in Kleinbuchstaben, alles in Großbuchstaben, erster Buchstabe groß oder unverändert.
help-site-case_conversion_download = Die Groß- und Kleinschreibung der Dateinamen beim Download ändern.
help-site-case_conversion_site_to_site = Die Groß- und Kleinschreibung der Dateinamen bei Übertragungen von Server zu Server ändern.
help-site-site_to_site_method = „Direkt“ sendet die Daten geradewegs von einem Server zum anderen. „Indirekt“ leitet sie über diesen Computer: langsamer, aber es funktioniert zwischen zwei beliebigen Servern.
help-site-source_uses_active_mode = Ist dieser Server die Quelle einer Übertragung von Server zu Server, ist er derjenige, der die Verbindung zum anderen aufbaut (PORT), statt auf sie zu warten.
help-site-target_uses_passive_mode = Ist dieser Server das Ziel einer Übertragung von Server zu Server, ist er derjenige, der auf die Verbindung wartet (PASV), statt sie aufzubauen.
help-site-use_skiplist = Die Überspringliste auf diesen Server anwenden.
help-site-skiplist = Namen, die nur auf diesem Server übersprungen werden, zusätzlich zur allgemeinen Überspringliste.
help-site-transfer_rules = Regeln für Dateiübertragungen nur für diesen Server; sie werden vor den allgemeinen geprüft.
help-site-synchronized_browsing = Das synchrone Navigieren einschalten, sobald dieser Server verbunden ist: Die beiden Dateifenster betreten und verlassen Ordner dann gemeinsam.
help-site-http_url = Die Webadresse, die dem Web-Stammverzeichnis des Servers entspricht. Damit liefert „URL kopieren“ die Webadresse von Dateien unterhalb dieses Ordners.
help-site-http_root_path = Der Ordner des Servers, den die obige Webadresse zeigt.
help-site-sftp_compression = Die SFTP-Verbindung komprimieren. Das hilft bei langsamen Leitungen und kostet Zeit bei schnellen.
help-site-sftp_ciphers = Chiffren nur für diesen Server, in bevorzugter Reihenfolge, anstelle derjenigen aus den Einstellungen.
help-site-sftp_macs = Integritätsalgorithmen nur für diesen Server, in bevorzugter Reihenfolge.
help-site-sftp_server = Das Programm, das auf dem Server für SFTP gestartet wird, anstelle seines Standard-Subsystems. Für Server, auf denen sftp-server an einem ungewöhnlichen Ort liegt oder über sudo laufen muss.
help-site-kill_ghost_logins = Lehnt glftpd eine Anmeldung ab, weil das Konto zu oft verbunden ist, erneut als "!user" anmelden; das veranlasst den Server, die hängen gebliebenen Verbindungen dieses Kontos zu schließen.
