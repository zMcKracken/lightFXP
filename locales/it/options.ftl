# La finestra Preferenze: i suoi testi, i nomi delle sezioni e un'etichetta
# per ogni impostazione. Le etichette sono quelle di FlashFXP, dove ne ha una.

prefs-title = Preferenze
prefs-search = Cerca opzioni
prefs-nothing-found = Nessuna opzione corrisponde alla ricerca.
prefs-apply = Applica
prefs-restore-defaults = Ripristina i valori predefiniti
prefs-structured-hint = Per ora si modifica come testo. Un valore non valido non viene salvato.
prefs-invalid = Questo valore non è valido: { $reason }
prefs-saved = Preferenze salvate.
prefs-add-line = Uno per riga
prefs-proxy-name = Nome
prefs-proxy-add = Aggiungi un proxy
prefs-proxy-type = Tipo
prefs-proxy-ask = Chiedi la password alla connessione
prefs-proxy-vault-locked = Il vault è bloccato: le password dei proxy digitate non sono state salvate.
prefs-proxy-password-hint = lascia vuoto per mantenere quella salvata

## Sezioni
prefs-section-general = Generale
prefs-section-behaviour = Opzioni
prefs-section-actions = Azioni
prefs-section-confirmations = Conferme
prefs-section-updates = Aggiornamenti
prefs-section-logging = Log
prefs-section-sounds = Eventi sonori
prefs-section-view_edit = Visualizzazione e modifica dei file
prefs-section-connection = Connessione
prefs-section-ident = Ident
prefs-section-proxies = Proxy
prefs-section-sftp = Cifratura SFTP
prefs-section-transfer = Trasferimento
prefs-section-filters = Filtri
prefs-section-rules = Regole di trasferimento dei file
prefs-section-interface = Interfaccia
prefs-section-colours = Colori
prefs-section-file_browser = Navigazione dei file
prefs-section-fonts = Caratteri
prefs-section-graph = Grafico
prefs-section-site = Impostazioni predefinite dei siti

## Gruppi delle opzioni dei singoli siti
prefs-group-listing = Elenco dei file
prefs-group-data = Connessione dati
prefs-group-connection = Connessione
prefs-group-keep_alive = Mantenimento della connessione
prefs-group-encryption = Cifratura
prefs-group-transfer = Trasferimento
prefs-group-browsing = Navigazione
prefs-group-sftp = SFTP
prefs-group-glftpd = glftpd

## Generale
opt-general-anonymous_email = Indirizzo e-mail per l'FTP anonimo
opt-general-status_line_limit = Numero massimo di righe nella finestra di stato della sessione
opt-general-quick_connect_history = Siti di Connessione rapida da tenere nella cronologia
opt-general-default_download_folder = Cartella di download predefinita
opt-general-use_last_working_folder = Usa l'ultima cartella di lavoro
opt-general-restore_queue_dialog = Coda: mostra la finestra di ripristino della coda all'avvio
opt-general-autosave_queue_on_change = Coda: salva automaticamente a ogni modifica
opt-general-autosave_queue_on_exit = Coda: salva automaticamente all'uscita
opt-general-language = Lingua
opt-general-unlock_from_keyring = Conserva la master password nel portachiavi di sistema

## Opzioni
opt-behaviour-minimize_to_tray = Riduci a icona nell'area di notifica
opt-behaviour-tab_switches_lists = Il tasto Tab passa da un elenco di file all'altro (stile v2.x)
opt-behaviour-extended_tray_tooltip = Suggerimento esteso sull'icona dell'area di notifica
opt-behaviour-activate_on_connect = Porta la finestra in primo piano alla connessione
opt-behaviour-popup_login_messages = Mostra i messaggi di accesso in una finestra
opt-behaviour-open_site_manager_on_startup = Apri Gestione siti all'avvio
opt-behaviour-start_with_transfer_status = Mostra lo stato di errori e trasferimenti all'avvio
opt-behaviour-remember_last_site = Ricorda l'ultimo sito usato in Gestione siti
opt-behaviour-enter_folder_after_create = Entra nella cartella dopo averla creata
opt-behaviour-semicolon_separates_raw_commands = Interpreta ; come separatore dei comandi diretti
opt-behaviour-quick_connect_in_history = Includi nella cronologia i siti di Connessione rapida
opt-behaviour-reveal_password = Sicurezza: mostra la password quando si seleziona il campo
opt-behaviour-screen_reader_caption = Titolo nella barra delle applicazioni adatto agli screen reader
opt-behaviour-single_colour_icon = Usa l'icona dell'applicazione a un solo colore

## Azioni
opt-actions-drag_drop = Trascinamento
opt-actions-drag_from_system = Trascinamento dal gestore di file
opt-actions-local_to_local = Trascinamento: da locale a locale
opt-actions-double_click_local = Doppio clic: elenco dei file locali
opt-actions-double_click_remote = Doppio clic: elenco dei file remoti
opt-actions-double_click_queue = Doppio clic: coda
opt-actions-enter_local = Tasto Invio: elenco dei file locali
opt-actions-enter_remote = Tasto Invio: elenco dei file remoti
opt-actions-clipboard_monitor = Controllo degli URL negli appunti
opt-actions-clipboard_auto_transfer = Appunti: trasferimento automatico

## Conferme
opt-confirmations-delete = Eliminazione di file e cartelle
opt-confirmations-move_items = Spostamento di file e cartelle
opt-confirmations-clear_queue = Svuotamento della coda
opt-confirmations-delete_queue_items = Eliminazione di elementi dalla coda
opt-confirmations-exit_with_queue = Uscita con la coda non vuota
opt-confirmations-exit_during_transfer = Uscita durante un trasferimento
opt-confirmations-save_site_changes = Salvataggio delle modifiche ai siti in Gestione siti
opt-confirmations-delete_saved_queue = Eliminazione di una coda nella finestra di ripristino della coda

## Aggiornamenti
opt-updates-check_automatically = Controlla automaticamente gli aggiornamenti
opt-updates-check_every_days = Controlla ogni N giorni
opt-updates-channel = Tipo di versione
opt-updates-web_proxy = Controllo degli aggiornamenti: tipo di connessione
opt-updates-web_proxy_address = Controllo degli aggiornamenti: indirizzo del proxy
opt-updates-web_proxy_port = Controllo degli aggiornamenti: porta del proxy
opt-updates-web_proxy_user = Controllo degli aggiornamenti: utente del proxy

## Log
opt-logging-enabled = Attiva i log globali
opt-logging-session_folders = Salva i log in cartelle distinte per ogni sessione
opt-logging-keep_logs = Numero di log da conservare su disco (0 = illimitato)
opt-logging-limit_megabytes = Dimensione massima del log di sessione (MB)
opt-logging-folder = Cartella dei log
opt-logging-session = Log: sessione
opt-logging-uploads = Log: upload
opt-logging-downloads = Log: download
opt-logging-site_to_site = Log: da sito a sito
opt-logging-successful = Log dei trasferimenti di file: riusciti
opt-logging-failed = Log dei trasferimenti di file: non riusciti
opt-logging-skipped = Log dei trasferimenti di file: saltati
opt-logging-summary = Log dei trasferimenti di file: riepilogo

## Eventi sonori
opt-sounds-enabled = Attiva gli eventi sonori
opt-sounds-connect = Suono: connessione
opt-sounds-disconnect = Suono: disconnessione
opt-sounds-connection_lost = Suono: connessione persa
opt-sounds-queue_complete = Suono: coda completata
opt-sounds-error = Suono: errore
opt-sounds-file_exists = Suono: il file esiste già
opt-sounds-keep_alive_sent = Suono: comando di mantenimento della connessione inviato
opt-sounds-transfer_error = Suono: errore di trasferimento
opt-sounds-schedule_start = Suono: inizio della pianificazione
opt-sounds-schedule_end = Suono: fine della pianificazione
opt-sounds-search_completed = Suono: ricerca di file sul server completata
opt-sounds-space_calculated = Suono: calcolo dello spazio sul server completato
opt-sounds-edit_uploaded = Suono: upload della modifica remota completato

## Visualizzazione e modifica dei file
opt-view_edit-viewer = Visualizzatore di file predefinito
opt-view_edit-editor = Editor di file predefinito
opt-view_edit-on_save = Modifica remota: azione predefinita al salvataggio
opt-view_edit-show_active_edits = Mostra la finestra delle modifiche in corso quando si modifica un file
opt-view_edit-remember_history = Ricorda la cronologia delle modifiche
opt-view_edit-history_includes_uploads = Includi gli upload nella cronologia delle modifiche
opt-view_edit-backup_before_upload = Crea una copia di backup del file originale all'upload
opt-view_edit-temporary_folder = Cartella per i file in visualizzazione o in modifica

## Connessione
opt-connection-quality_of_service = QoS rispettoso della rete
opt-connection-limit_active_ports = Modalità attiva (PORT): limita l'intervallo delle porte locali
opt-connection-active_port_minimum = Modalità attiva: porta più bassa
opt-connection-active_port_maximum = Modalità attiva: porta più alta
opt-connection-active_address = Forza la modalità attiva a usare questo indirizzo IP
opt-connection-active_address_only_when_needed = Usa questo IP solo per le connessioni SSL/TLS e su porte diverse dalla 21
opt-connection-listing_cache_megabytes = Memoria per gli elenchi in cache (MB)
opt-connection-nat_workaround = Aggira i router che riscrivono i comandi FTP

## Ident
opt-ident-enabled = Attiva Ident
opt-ident-only_while_connecting = Ident: attiva solo durante la connessione
opt-ident-user = Ident: ID utente
opt-ident-system = Ident: sistema
opt-ident-port = Ident: porta

## Proxy
opt-proxies-profiles = Server proxy
opt-proxies-default_profile = Server proxy predefinito

## Cifratura SFTP
opt-sftp-ciphers = Cifrari SFTP, in ordine
opt-sftp-macs = MAC SFTP, in ordine
opt-sftp-no_compression_on_local_network = Compressione SFTP: disattiva per i trasferimenti nella rete locale

## Trasferimento
opt-transfer-mode = Modalità di trasferimento (predefinita)
opt-transfer-smart_mode = Usa la gestione intelligente della modalità quando è selezionata quella automatica
opt-transfer-on_complete = Al termine dei trasferimenti (predefinito)
opt-transfer-retry_failed_before_completing = Al termine dei trasferimenti: prima azzera e ritenta quelli non riusciti
opt-transfer-confirm_completion_action = Al termine dei trasferimenti: chiedi conferma
opt-transfer-retry_at_bottom = Ritenta i trasferimenti non riusciti: prima spostali in fondo alla coda
opt-transfer-retry_uploads = Ritenta i trasferimenti non riusciti: upload, N volte
opt-transfer-retry_downloads = Ritenta i trasferimenti non riusciti: download, N volte
opt-transfer-retry_site_to_site = Ritenta i trasferimenti non riusciti: da sito a sito, N volte
opt-transfer-check_free_space = Controlla lo spazio libero prima del download
opt-transfer-flash_on_complete = Fai lampeggiare la finestra al termine dei trasferimenti
opt-transfer-remove_empty_folder_on_failure = Rimuovi la cartella vuota se l'upload non riesce
opt-transfer-follow_symbolic_links = Segui i collegamenti simbolici in modo ricorsivo
opt-transfer-close_unused_connections = Chiudi le connessioni ai server inutilizzate durante il trasferimento
opt-transfer-remove_failed_from_queue = Rimuovi dalla coda i trasferimenti non riusciti
opt-transfer-stalled_seconds = Riavvia un trasferimento se non passano dati per N secondi
opt-transfer-no_mode_z_on_local_network = MODE Z: disattiva per i server della rete locale
opt-transfer-mode_z_level = MODE Z: livello di compressione
opt-transfer-no_speed_limit_on_local_network = Limiti di velocità: disattiva per i server della rete locale
opt-transfer-disk_buffer_kilobytes = Buffer del disco (KB)
opt-transfer-measure_local_folders = Calcola in background la dimensione delle cartelle locali
opt-transfer-run_after_transfer = Programma da eseguire dopo ogni trasferimento
opt-transfer-run_after_transfer_arguments = Argomenti del programma eseguito dopo ogni trasferimento
opt-transfer-caption_transfer = Titolo della finestra durante un trasferimento
opt-transfer-caption_site_to_site = Titolo della finestra durante un trasferimento da sito a sito

## Filtri
opt-filters-ascii = File trasferiti come testo (ASCII)
opt-filters-skiplist = Lista di esclusione
opt-filters-skiplist_enabled = Attiva la lista di esclusione
opt-filters-skip_empty_files = Salta i file da 0 byte
opt-filters-skip_empty_folders = Salta le cartelle vuote
opt-filters-skipped_colour = Colore degli elementi saltati
opt-filters-skip_when = Quando saltare
opt-filters-priority = Lista delle priorità
opt-filters-highlights = Evidenziazioni
opt-filters-highlights_enabled = Attiva le evidenziazioni
opt-filters-selective = Insiemi di trasferimento selettivo

## Regole di trasferimento dei file
opt-rules-rules = Regole di trasferimento dei file
opt-rules-no_match = Se nessuna regola corrisponde
opt-rules-on_error = In caso di errore di trasferimento
opt-rules-ask_timeout_seconds = Alla richiesta, attendi N secondi e poi sovrascrivi (0 = attendi)
opt-rules-rollback_kb = KB di cui arretrare alla ripresa di un download
opt-rules-resume_binary_only = Riprendi solo i file trasferiti in modalità binaria
opt-rules-request_size_and_date = Richiedi dimensione e data prima del trasferimento
opt-rules-preserve_date_upload = Conserva la data dei file: upload
opt-rules-preserve_date_download = Conserva la data dei file: download
opt-rules-preserve_date_site_to_site = Conserva la data dei file: da sito a sito

## Interfaccia
opt-interface-theme = Tema
opt-interface-panes = Disposizione: pannelli principali
opt-interface-queue_and_status = Disposizione: coda e stato
opt-interface-folder_tree = Disposizione: albero delle cartelle
opt-interface-queue_position = Posizione: coda e stato
opt-interface-graph_position = Posizione: grafico dei trasferimenti
opt-interface-list_style = Icone dell'elenco dei file
opt-interface-break_menu_at = Spezza i menu dopo (righe)
opt-interface-speed_format = Formato della velocità
opt-interface-size_format = Formato delle dimensioni
opt-interface-show_left_tree = Mostra l'albero delle cartelle di sinistra
opt-interface-show_right_tree = Mostra l'albero delle cartelle di destra
opt-interface-show_status = Mostra la finestra di stato
opt-interface-show_queue = Mostra la finestra della coda
opt-interface-show_raw_command_line = Mostra la riga dei comandi diretti
opt-interface-show_graph = Mostra il grafico
opt-interface-log_timestamps = Finestra di stato: data e ora
opt-interface-log_side_tags = Finestra di stato: etichette identificative

## Colori
opt-colours-list_text = Elenco dei file: testo
opt-colours-list_background = Elenco dei file: sfondo
opt-colours-list_background_offline = Elenco dei file: sfondo (non connesso)
opt-colours-bar_active = Barra delle informazioni: attiva
opt-colours-bar_normal = Barra delle informazioni: normale
opt-colours-log_command = Finestra di stato: comando
opt-colours-log_reply_left = Finestra di stato: risposta del server di sinistra
opt-colours-log_reply_right = Finestra di stato: risposta del server di destra
opt-colours-log_error = Finestra di stato: errore
opt-colours-log_info = Finestra di stato: informazione
opt-colours-log_queue_completed = Finestra di stato: coda completata
opt-colours-log_url = Finestra di stato: URL
opt-colours-log_background = Finestra di stato: sfondo
opt-colours-progress_existing = Barra di avanzamento: parte già presente
opt-colours-progress_new = Barra di avanzamento: parte nuova
opt-colours-progress_blend = Barra di avanzamento: sfuma con il tema

## Navigazione dei file
opt-file_browser-sort_local = Ordinamento predefinito: locale
opt-file_browser-sort_local_descending = Ordinamento predefinito: locale, decrescente
opt-file_browser-sort_remote = Ordinamento predefinito: remoto
opt-file_browser-sort_remote_descending = Ordinamento predefinito: remoto, decrescente
opt-file_browser-autosize_file_columns = Adatta automaticamente le colonne dell'elenco dei file
opt-file_browser-autosize_queue_columns = Adatta automaticamente le colonne della coda
opt-file_browser-folders_first = Raggruppa le cartelle in cima
opt-file_browser-links_after_folders = Raggruppa i collegamenti simbolici a cartelle sotto le cartelle normali
opt-file_browser-full_row_select = Selezione dell'intera riga
opt-file_browser-grid_lines = Linee della griglia
opt-file_browser-tree_auto_expand = Albero delle cartelle: espandi automaticamente le cartelle
opt-file_browser-tree_double_click = Albero delle cartelle: doppio clic per cambiare cartella
opt-file_browser-show_hidden_local = Pannello locale: mostra file, cartelle e unità nascosti
opt-file_browser-show_hidden_remote = Pannello dei siti: mostra i file nascosti (nomi che iniziano con un punto)
opt-file_browser-folders_in_selection_size = Conta le cartelle nella dimensione della selezione
opt-file_browser-delete_to_bin = Sposta nel cestino i file locali eliminati

## Caratteri
opt-fonts-application = Carattere: applicazione
opt-fonts-file_list = Carattere: elenco dei file
opt-fonts-status = Carattere: finestra di stato
opt-fonts-queue = Carattere: finestra della coda
opt-fonts-graph = Carattere: grafico

## Grafico
opt-graph-clear_on_connect = Azzera il grafico alla connessione
opt-graph-monitor = Grafico: monitoraggio
opt-graph-scale = Grafico: valori di scala
opt-graph-no_hint = Grafico: disattiva la finestra dei suggerimenti
opt-graph-grid = Grafico: stile della griglia
opt-graph-kind = Grafico: tipo
opt-graph-maximum_kbps = Grafico: valore massimo (KB/s)
opt-graph-colour_transfer = Colore del grafico: trasferimento
opt-graph-colour_text = Colore del grafico: testo
opt-graph-colour_grid = Colore del grafico: griglia
opt-graph-colour_border = Colore del grafico: bordo
opt-graph-colour_graph_background = Colore del grafico: sfondo del grafico
opt-graph-colour_background = Colore del grafico: sfondo

## Impostazioni predefinite dei siti
opt-site-list_command = Comando di elenco
opt-site-list_parameters = Parametri del listato
opt-site-cache_directories = Metti in cache le cartelle
opt-site-cache_refresh_on_transfer = Cache delle cartelle: aggiorna al trasferimento di file
opt-site-cache_expiry_minutes = Cache delle cartelle: scade dopo N minuti (0 = mai)
opt-site-character_encoding = Codifica dei caratteri
opt-site-strict_character_encoding = Codifica dei caratteri rigorosa
opt-site-use_feat = Chiedi al server le sue funzioni (FEAT)
opt-site-data_mode = Modalità della connessione dati
opt-site-passive_address = Indirizzo usato per le connessioni in modalità passiva
opt-site-use_active_address = Forza un indirizzo IP personalizzato in modalità attiva
opt-site-resume_support = Supporto della ripresa
opt-site-resume_uploads_with_appe = Usa APPE per riprendere gli upload
opt-site-pret = Invia PRET prima dei trasferimenti
opt-site-mode_z_list = Compressione (MODE Z): elenco
opt-site-mode_z_upload = Compressione (MODE Z): upload
opt-site-mode_z_download = Compressione (MODE Z): download
opt-site-mode_z_site_to_site = Compressione (MODE Z): da sito a sito
opt-site-connect_timeout_seconds = Tempo massimo di connessione (secondi)
opt-site-retry_delay_seconds = Attesa tra i tentativi (secondi)
opt-site-retry_count = Numero di tentativi
opt-site-bind_address = Indirizzo IP locale da usare
opt-site-ident_user = ID utente Ident
opt-site-send_buffer = Dimensione del buffer TCP/IP: invio
opt-site-receive_buffer = Dimensione del buffer TCP/IP: ricezione
opt-site-keep_alive = Invia comandi per mantenere attiva la connessione
opt-site-keep_alive_command = Mantenimento della connessione: comando
opt-site-keep_alive_interval_seconds = Mantenimento della connessione: intervallo (secondi)
opt-site-keep_alive_stop_after_minutes = Mantenimento della connessione: interrompi dopo N minuti (0 = mai)
opt-site-noop_during_transfer = Invia il comando NOOP durante il trasferimento (sconsigliato)
opt-site-noop_during_transfer_interval_seconds = NOOP durante il trasferimento: intervallo (secondi)
opt-site-secure_listing = Elenco dei file cifrato
opt-site-secure_transfers = Trasferimenti di file cifrati
opt-site-secure_site_to_site = Trasferimenti da sito a sito cifrati
opt-site-allow_clear_site_to_site = Consenti i trasferimenti da sito a sito in chiaro quando cifrare è impossibile
opt-site-check_data_certificate = Controlla il certificato delle connessioni dati
opt-site-clear_command_channel = Dopo l'accesso usa il canale dei comandi in chiaro (CCC)
opt-site-tls_compression = TLS: usa la compressione (obsoleto)
opt-site-tls_ciphers = TLS: cifrari (obsoleto)
opt-site-tls_minimum_version = TLS: versione minima del protocollo
opt-site-download_limit_kbps = Limite di velocità: download (KB/s, 0 = nessuno)
opt-site-upload_limit_kbps = Limite di velocità: upload (KB/s, 0 = nessuno)
opt-site-case_conversion_upload = Conversione di maiuscole e minuscole nei nomi dei file: upload
opt-site-case_conversion_download = Conversione di maiuscole e minuscole nei nomi dei file: download
opt-site-case_conversion_site_to_site = Conversione di maiuscole e minuscole nei nomi dei file: da sito a sito
opt-site-site_to_site_method = Metodo da sito a sito
opt-site-source_uses_active_mode = Da sito a sito: come origine, usa la modalità attiva (PORT)
opt-site-target_uses_passive_mode = Da sito a sito: come destinazione, usa la modalità passiva (PASV)
opt-site-simultaneous_transfers = Trasferimenti simultanei su connessioni separate
opt-site-use_skiplist = Usa la lista di esclusione
opt-site-skiplist = Lista di esclusione personalizzata
opt-site-transfer_rules = Regole di trasferimento dei file personalizzate
opt-site-synchronized_browsing = Attiva la navigazione sincronizzata alla connessione
opt-site-http_url = Mappatura per Copia URL: URL HTTP
opt-site-http_root_path = Mappatura per Copia URL: percorso della radice web sul server
opt-site-sftp_version = SFTP: versione del protocollo
opt-site-sftp_compression = SFTP: attiva la compressione
opt-site-sftp_ciphers = SFTP: cifrari personalizzati, in ordine
opt-site-sftp_macs = SFTP: MAC personalizzati, in ordine
opt-site-sftp_server = SFTP: programma server personalizzato
opt-site-kill_ghost_logins = Con "troppe connessioni", accedi di nuovo per chiudere quelle rimaste aperte

## Le alternative delle impostazioni a scelta
choice-active = Attiva (PORT)
choice-always = Sempre
choice-announced = Come lo annuncia il server
choice-ansi = ANSI
choice-ascii = Testo (ASCII)
choice-ask = Chiedi
choice-attributes = Attributi
choice-auto = Automatico
choice-automatic = Trasferimenti automatici
choice-beta = Beta
choice-binary = Binario
choice-both = Entrambi
choice-bottom = In basso
choice-bytes = Byte
choice-continuously = Continuamente
choice-copy = Copia
choice-custom = Personalizzato
choice-cwd = CWD
choice-dark = Scuro
choice-date = Data
choice-details = Dettagli
choice-direct = Diretto (FXP)
choice-disconnect = Disconnetti
choice-dotted = Punteggiato
choice-during-transfer = Durante i trasferimenti
choice-edit = Modifica
choice-execute = Apri
choice-extension = Estensione
choice-first-upper = Iniziale maiuscola
choice-group = Gruppo
choice-hibernate = Iberna
choice-horizontal = Orizzontale
choice-idle = Non fare nulla
choice-indirect = Indiretto (attraverso questo computer)
choice-kilobits-per-second = kbit/s
choice-kilobytes = Kilobyte
choice-kilobytes-per-second = KB/s
choice-large-icons = Icone grandi
choice-left = Sinistra
choice-light = Chiaro
choice-line = Linea
choice-list = LIST
choice-log-off = Termina la sessione
choice-lower = Minuscole
choice-manual = Trasferimenti manuali
choice-mlsd = MLSD
choice-move = Sposta
choice-name = Nome
choice-never = Mai
choice-no = No
choice-none = Nessuno
choice-noop = NOOP
choice-nothing = Niente
choice-off = Disattivato
choice-on = Attivato
choice-open-both = Apri entrambe
choice-open-source = Apri l'origine
choice-open-target = Apri la destinazione
choice-overwrite = Sovrascrivi
choice-owner = Proprietario
choice-passive = Passiva (PASV)
choice-previous = Come l'ultima volta
choice-prompt = Chiedi
choice-pwd = PWD
choice-queue = Accoda
choice-quit = Esci dall'applicazione
choice-refresh = Aggiorna l'elenco
choice-rename = Rinomina
choice-resume = Riprendi
choice-right = Destra
choice-shut-down = Spegni
choice-site-address = L'indirizzo del sito
choice-size = Dimensione
choice-skip = Salta
choice-sleep = Sospendi
choice-small-icons = Icone piccole
choice-solid = Pieno
choice-stable = Stabile
choice-stat-l = STAT -l
choice-system = Come il sistema
choice-three-d = 3D
choice-tls10 = TLS 1.0
choice-tls11 = TLS 1.1
choice-tls12 = TLS 1.2
choice-tls13 = TLS 1.3
choice-top = In alto
choice-transfer = Trasferisci
choice-under-queue = Sotto la coda
choice-under-status = Sotto la finestra di stato
choice-upload = Upload
choice-upper = Maiuscole
choice-use-rules = Usa le regole
choice-utf8 = UTF-8
choice-v2 = 2
choice-v3 = 3
choice-v4 = 4
choice-v5 = 5
choice-v6 = 6
choice-vertical = Verticale
choice-view = Visualizza
choice-while-connected = Durante la connessione
choice-yes = Sì

# Dove un'alternativa ha, per una certa opzione, un significato diverso dal solito.
choice-updates-web_proxy-direct = Connessione diretta
choice-interface-list_style-list = Elenco
choice-graph-kind-solid = Pieno

# The editors of rules, skip list and highlights.
choice-any = Qualsiasi
choice-smaller = Più piccolo
choice-equal = Uguale
choice-larger = Più grande
choice-different = Diverso
choice-older = Più vecchio
choice-newer = Più recente
choice-download = Download
choice-site-to-site = Da sito a sito
choice-file-name = Nome del file
choice-folder-name = Nome della cartella
choice-file-path = Percorso del file
choice-folder-path = Percorso della cartella
prefs-rules-size = Dimensione a destinazione
prefs-rules-date = Data a destinazione
prefs-rules-transfer = Trasferimento
prefs-rules-action = Azione
prefs-rules-add = Aggiungi una regola
prefs-skip-pattern = Maschera
prefs-skip-compare = Confronta con
prefs-skip-add = Aggiungi una voce
prefs-highlight-colour = Colore
prefs-highlight-add = Aggiungi un'evidenziazione
prefs-up = Sposta su
prefs-down = Sposta giù
