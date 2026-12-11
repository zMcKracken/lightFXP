# La guida nel menu Aiuto: argomenti generali, poi una spiegazione per ogni opzione
# delle preferenze e dei siti.

menu-help-guide = Guida
help-title = Guida di LightFXP
help-search = Cerca nella guida
help-nothing-found = Nella guida non c'è nulla che corrisponda alla ricerca.
help-topics = Argomenti
help-options = Opzioni, sezione per sezione
help-site-options-note = Sono i valori da cui parte ogni sito. In Gestione siti ciascuno si può cambiare per un solo sito; un sito che lascia un'opzione su "Globale" segue ciò che è impostato qui.

## Argomenti generali

help-topic-start = Per iniziare
help-topic-start-p1 = La finestra ha due pannelli affiancati. Ogni pannello mostra i file di questo computer oppure quelli di un sito. Sotto ci sono la coda, con ciò che attende di essere trasferito, e la finestra di stato, con il dialogo tra il programma e i siti.
help-topic-start-p2 = Per connetterti, scrivi un indirizzo nella barra in alto (per esempio ftp://host, ftpes://host per l'FTP cifrato, ftps://host per il TLS implicito, sftp://host) e premi Connetti. I siti che usi spesso si conservano in Gestione siti, con la password in un vault cifrato. Ogni pannello ha anche un pulsante Collega con i siti salvati, così un sito si può mostrare in uno qualsiasi dei due pannelli.
help-topic-start-p3 = Con un doppio clic su una cartella vi si entra; la riga ".." in cima riporta alla cartella superiore. Il percorso del pannello si può anche scrivere. Il tasto destro del mouse su un file apre il menu con tutto ciò che se ne può fare. Un clic sull'intestazione di una colonna ordina la lista per quella colonna; un altro clic inverte l'ordine.

help-topic-transfers = Trasferire i file
help-topic-transfers-p1 = Seleziona file o cartelle in un pannello e scegli Trasferisci: vanno nella cartella mostrata nell'altro pannello. Tra questo computer e un sito è un upload o un download; tra due siti è un trasferimento da sito a sito. Accoda li aggiunge alla coda senza avviare nulla.
help-topic-transfers-p2 = Una riga si può anche trascinare da un pannello all'altro, e i file si possono rilasciare sulla finestra dal gestore di file del sistema. Che cosa fanno un rilascio o un doppio clic si sceglie in Azioni.
help-topic-transfers-p3 = Quando un file c'è già, decidono le regole di trasferimento dei file: sovrascrivere, riprendere, saltare o chiedere, secondo le dimensioni e le date dei due file. Un trasferimento che non riesce viene ritentato tante volte quante ne indicano le preferenze.

help-topic-fxp = Trasferimenti da sito a sito (FXP)
help-topic-fxp-p1 = Con un sito in ciascun pannello, i file viaggiano direttamente da un server all'altro senza passare da questo computer. Un server resta in ascolto e l'altro vi si connette; il programma prova la disposizione chiesta dalle opzioni del sito e, se viene rifiutata, quella opposta.
help-topic-fxp-p2 = I dati tra i due server si possono cifrare quando almeno uno dei due può fare da client TLS (SSCN o CPSV, come sanno fare glftpd, ProFTPD e DrFTPD). Quando non può nessuno dei due, il trasferimento viene rifiutato, a meno che il sito non consenta di farlo in chiaro.
help-topic-fxp-p3 = Il metodo "Indiretto" fa invece passare i dati da questo computer: è più lento, ma funziona tra due siti qualsiasi, anche SFTP.

help-topic-queue = La coda
help-topic-queue-p1 = La coda viene eseguita dall'alto, un elemento alla volta. Dal loro menu gli elementi si possono spostare, rimuovere, riprovare o segnare come non riusciti. La coda si può salvare con un nome e caricare di nuovo, e viene conservata da un avvio all'altro se le preferenze lo prevedono.
help-topic-queue-p2 = Coda > Pianificazione imposta un giorno e un'ora in cui la coda parte da sola, e che cosa fare quando ha finito. Al termine di un trasferimento il programma può anche disconnettersi, chiudersi, oppure sospendere o spegnere il computer.

help-topic-tools = Strumenti
help-topic-tools-p1 = Confronta cartelle seleziona in ciascun pannello ciò che l'altro non ha. Navigazione sincronizzata fa entrare e uscire dalle cartelle i due pannelli insieme. Cerca file sul server cerca nomi, dimensioni e date sotto una cartella di un sito, e Spazio usato sul server somma ciò che una cartella contiene.
help-topic-tools-p2 = Visualizza e Modifica aprono un file di un sito con un programma di questo computer; un file modificato viene rimandato al sito quando lo si salva. Il menu Comandi contiene comandi tuoi da inviare a un sito, e la riga dei comandi diretti sotto la finestra di stato invia qualsiasi cosa vi si scriva.

help-topic-security = Password e cifratura
help-topic-security-p1 = Le password, le chiavi private e le password dei proxy sono conservate in un vault cifrato con una master password; nei file delle impostazioni non viene scritto nulla di segreto. La master password si può tenere nell'archivio delle credenziali del sistema, così non viene chiesta a ogni avvio.
help-topic-security-p2 = Un certificato o una chiave host SSH non conosciuti vengono mostrati con la loro impronta e vanno approvati una volta; poi vengono ricordati insieme al sito. Una chiave host che cambia non viene mai accettata in silenzio.
help-topic-security-p3 = I siti che offrono solo una cifratura vecchia (TLS 1.0 e 1.1, o cifrari vecchi) si raggiungono solo dopo il tuo consenso, e la scelta viene conservata con il sito.

help-topic-settings = Preferenze e opzioni dei siti
help-topic-settings-p1 = Strumenti > Preferenze contiene ciò che vale per tutto il programma. Ogni opzione si può trovare con la casella di ricerca in cima a quella finestra, e ogni sezione si può riportare ai valori originali.
help-topic-settings-p2 = Ciò che riguarda la connessione a un server si imposta sito per sito in Gestione siti. La sezione "Impostazioni predefinite dei siti" delle preferenze dà i valori che un sito usa quando lascia un'opzione su "Globale".
help-topic-settings-p3 = Il resto di questa guida spiega ogni opzione, nell'ordine delle preferenze.

## Sezioni

help-section-general = Le scelte di base: chi sei per i siti anonimi, dove vanno i download, la lingua, e se la coda viene conservata da un avvio all'altro.
help-section-behaviour = Come si comporta la finestra: che cosa fa all'avvio e alla connessione, l'icona nell'area di notifica, e piccole abitudini della tastiera.
help-section-actions = Che cosa fanno un doppio clic, il tasto Invio e un trascinamento in ciascun elenco, e che cosa succede quando l'indirizzo di un file viene copiato altrove nel computer.
help-section-confirmations = Quali azioni chiedono conferma prima di essere eseguite.
help-section-updates = Se e ogni quanto il programma cerca una versione più recente. Si limita ad avvisarti: da solo non scarica né sostituisce mai nulla.
help-section-logging = Che cosa viene scritto nei file di log su disco, dove, e quanto ne viene conservato.
help-section-sounds = Un file sonoro (WAV) per ogni cosa che può succedere mentre non stai guardando la finestra.
help-section-view_edit = Quali programmi aprono i file di un sito per visualizzarli e modificarli, e che cosa succede quando un file modificato viene salvato.
help-section-connection = Impostazioni di rete che valgono per ogni connessione, soprattutto per la modalità attiva (PORT), in cui è il server a connettersi a questo computer.
help-section-ident = Il piccolo servizio Ident che alcuni server interrogano quando ti connetti, per conoscere un nome utente.
help-section-proxies = I server proxy attraverso cui possono passare le connessioni, e quello usato quando un sito non ne sceglie uno.
help-section-sftp = Gli algoritmi di cifratura offerti ai server SFTP.
help-section-transfer = Come vengono eseguiti i trasferimenti: testo o binario, tentativi, che cosa fare quando tutto è finito, compressione e velocità.
help-section-filters = Quali file vengono esclusi, quali passano per primi, quali vengono inviati come testo e quali sono mostrati a colori.
help-section-rules = Che cosa fare quando un file da trasferire è già a destinazione, e come vengono gestiti i trasferimenti ripresi e le date dei file.
help-section-interface = Come è disposta la finestra e quali delle sue parti vengono mostrate.
help-section-colours = I colori degli elenchi, della finestra di stato e della barra di avanzamento. Un valore vuoto lascia il colore del tema.
help-section-file_browser = Come vengono ordinati e disegnati gli elenchi dei file, e come avvengono le eliminazioni locali.
help-section-fonts = La dimensione del testo in ciascuna parte della finestra. Viene usata solo la dimensione indicata; il tipo di carattere è quello del programma.
help-section-graph = Il grafico della velocità di trasferimento negli ultimi minuti: quando viene aggiornato e come viene disegnato.
help-section-site = Ciò che regola la connessione a un server: elenco dei file, connessioni dati, mantenimento della connessione, cifratura, dettagli del trasferimento.

## Generale

help-general-anonymous_email = L'indirizzo e-mail inviato come password quando si accede a un sito in modo anonimo. I server lo chiedono solo per consuetudine; va bene un indirizzo qualsiasi.
help-general-status_line_limit = Quante righe conserva la finestra di stato. Raggiunto il limite, le righe più vecchie vengono eliminate.
help-general-quick_connect_history = Quanti indirizzi scritti nella barra di connessione vengono ricordati. Con zero non se ne ricorda nessuno.
help-general-default_download_folder = La cartella di questo computer mostrata all'avvio del programma. Se è vuota si usa la tua cartella home.
help-general-use_last_working_folder = Parte dalla cartella di questo computer che era mostrata all'ultima chiusura del programma, invece che dalla cartella di download predefinita.
help-general-restore_queue_dialog = Quando l'ultima esecuzione ha lasciato elementi in coda, all'avvio chiede se rimetterli, invece di ripristinarli senza chiedere.
help-general-autosave_queue_on_change = Salva la coda su disco a ogni modifica, così non si perde nulla se il programma o il computer si fermano all'improvviso.
help-general-autosave_queue_on_exit = Salva la coda alla chiusura del programma. Con questa opzione e la precedente entrambe disattivate, la coda non viene conservata da un avvio all'altro.
help-general-language = La lingua del programma. Cambia subito, senza riavviare.
help-general-unlock_from_keyring = Conserva la master password del vault nell'archivio delle credenziali del sistema (il portachiavi su Linux, Keychain su macOS, Credential Manager su Windows), così il vault si apre da solo quando hai effettuato l'accesso al sistema.

## Opzioni

help-behaviour-minimize_to_tray = Quando viene ridotta a icona, la finestra lascia la barra delle applicazioni per un'icona nell'area di notifica; un clic sull'icona la riporta. Sotto Wayland un programma non può nascondere la propria finestra: lì l'icona resta visibile finché l'opzione è attiva, e un clic porta la finestra in primo piano. Se il desktop non ha un'area di notifica non succede nulla.
help-behaviour-tab_switches_lists = Il tasto Tab passa da un elenco di file all'altro, come nelle vecchie versioni di FlashFXP, invece di scorrere tutti i controlli della finestra.
help-behaviour-extended_tray_tooltip = L'icona nell'area di notifica dice anche che cosa si sta trasferendo, a quale velocità, e quanti elementi attendono in coda.
help-behaviour-activate_on_connect = Porta la finestra in primo piano quando la connessione a un sito riesce.
help-behaviour-popup_login_messages = Mostra in una finestra a parte ciò che un sito dice all'accesso (il suo messaggio di benvenuto).
help-behaviour-open_site_manager_on_startup = Apre Gestione siti appena il programma parte.
help-behaviour-start_with_transfer_status = All'avvio mette la finestra di stato sulla vista che mostra solo trasferimenti ed errori, invece che sull'intero dialogo con i siti.
help-behaviour-remember_last_site = Quando si apre Gestione siti, seleziona l'ultimo sito a cui ci si è connessi.
help-behaviour-enter_folder_after_create = Dopo aver creato una nuova cartella, vi entra.
help-behaviour-semicolon_separates_raw_commands = Nella riga dei comandi diretti, un punto e virgola separa più comandi inviati uno dopo l'altro. Disattivala per inviare comandi che contengono un punto e virgola.
help-behaviour-quick_connect_in_history = Ricorda gli indirizzi scritti nella barra di connessione, così si possono scegliere di nuovo.
help-behaviour-reveal_password = Mostra in chiaro la password di un sito mentre il suo campo è selezionato in Gestione siti. Altrimenti resta nascosta.
help-behaviour-screen_reader_caption = Mette il nome del sito prima del nome del programma nel titolo della finestra, che è ciò che gli screen reader annunciano per primo.
help-behaviour-single_colour_icon = Mantiene l'icona della finestra sempre uguale. Se è disattivata, l'icona porta un punto che dice che cosa sta facendo il programma: rosso non connesso, arancione in connessione, blu connesso, verde in trasferimento. Non tutti i sistemi lo mostrano.

## Azioni

help-actions-drag_drop = Che cosa succede quando si trascinano file da un pannello all'altro: trasferirli subito, aggiungerli alla coda, oppure niente.
help-actions-drag_from_system = Che cosa succede ai file rilasciati sulla finestra dal gestore di file del sistema: trasferirli nel pannello su cui cadono, accodarli, oppure niente.
help-actions-local_to_local = Che cosa fa un trascinamento quando entrambi i pannelli mostrano cartelle di questo computer: spostare i file o copiarli.
help-actions-double_click_local = Che cosa fa un doppio clic su un file di questo computer: aprirlo, trasferirlo, accodarlo, visualizzarlo o modificarlo. In una cartella si entra sempre.
help-actions-double_click_remote = Che cosa fa un doppio clic su un file di un sito: trasferirlo, accodarlo, visualizzarlo o modificarlo, oppure niente. In una cartella si entra sempre.
help-actions-double_click_queue = Che cosa fa un doppio clic su un elemento della coda, per esempio mostrare nei pannelli la sua cartella di origine o di destinazione.
help-actions-enter_local = Che cosa fa il tasto Invio con il file selezionato in un elenco di questo computer.
help-actions-enter_remote = Che cosa fa il tasto Invio con il file selezionato in un elenco di un sito.
help-actions-clipboard_monitor = Sorveglia gli appunti alla ricerca di indirizzi di file su un sito (ftp://, ftpes://, ftps://, sftp://). Quando ne viene copiato uno in un punto qualsiasi del computer, il programma si connette, va alla cartella e accoda il file. Attivato, disattivato, oppure come è stato lasciato con l'interruttore nel menu Strumenti. Gli appunti vengono letti solo mentre l'opzione è attiva.
help-actions-clipboard_auto_transfer = Avvia subito il trasferimento di un indirizzo copiato, invece di limitarsi ad aggiungerlo alla coda.

## Conferme

help-confirmations-delete = Chiede conferma prima di eliminare file o cartelle.
help-confirmations-move_items = Chiede conferma prima di spostare file o cartelle trascinandoli.
help-confirmations-clear_queue = Chiede conferma prima di svuotare la coda.
help-confirmations-delete_queue_items = Chiede conferma prima di rimuovere elementi dalla coda.
help-confirmations-exit_with_queue = Chiede conferma prima di chiudere il programma mentre ci sono elementi in attesa nella coda.
help-confirmations-exit_during_transfer = Chiede conferma prima di chiudere il programma mentre è in corso un trasferimento.
help-confirmations-save_site_changes = In Gestione siti, chiede se salvare un sito modificato prima di lasciarlo. Se è disattivata, le modifiche vengono salvate senza chiedere.
help-confirmations-delete_saved_queue = Chiede conferma prima di eliminare una coda salvata dall'elenco delle code.

## Aggiornamenti

help-updates-check_automatically = Cerca da solo una versione più recente. Una finestra compare solo quando ce n'è una; Aiuto > Controlla aggiornamenti la cerca in qualsiasi momento.
help-updates-check_every_days = Quanti giorni passano tra un controllo automatico e il successivo, da 1 a 30.
help-updates-channel = Quali versioni contano: solo quelle stabili, oppure anche le beta.
help-updates-web_proxy = Come il controllo raggiunge il web: direttamente, secondo la configurazione del sistema (le consuete variabili del proxy), oppure attraverso il proxy indicato sotto.
help-updates-web_proxy_address = Il nome host o l'indirizzo del proxy web usato per il controllo.
help-updates-web_proxy_port = La porta di quel proxy web.
help-updates-web_proxy_user = Il nome utente per quel proxy web, se lo richiede.

## Log

help-logging-enabled = Scrive i file di log su disco. Finché è disattivata, nulla di ciò che segue ha effetto.
help-logging-session_folders = Dà a ogni esecuzione del programma una cartella propria per i suoi log, invece di aggiungerli agli stessi file.
help-logging-keep_logs = Quanti log vengono conservati su disco; oltre quel numero i più vecchi vengono eliminati. Con zero si conservano tutti.
help-logging-limit_megabytes = La dimensione massima che un log di sessione può raggiungere, in megabyte. Con zero non c'è limite.
help-logging-folder = Dove vengono scritti i log. Se è vuota si usa la cartella dei log accanto alle impostazioni.
help-logging-session = Registra nel log il dialogo con i siti: comandi inviati e risposte ricevute. Le password non vengono mai scritte.
help-logging-uploads = Tiene un log degli upload.
help-logging-downloads = Tiene un log dei download.
help-logging-site_to_site = Tiene un log dei trasferimenti da sito a sito.
help-logging-successful = Nei log dei trasferimenti, scrive i file trasferiti.
help-logging-failed = Nei log dei trasferimenti, scrive i file non riusciti, con il motivo.
help-logging-skipped = Nei log dei trasferimenti, scrive i file saltati, con il motivo.
help-logging-summary = Alla fine di ogni coda, scrive una riga con il numero di file trasferiti, non riusciti e saltati.

## Eventi sonori

help-sounds-enabled = Riproduce i suoni scelti sotto. Se è disattivata il programma resta muto, qualunque file sia impostato.
help-sounds-connect = Il file WAV riprodotto quando un pannello si connette a un sito. Vuoto per nessun suono.
help-sounds-disconnect = Il file WAV riprodotto quando un pannello si disconnette da un sito perché l'hai chiesto tu.
help-sounds-connection_lost = Il file WAV riprodotto quando si scopre che una connessione è caduta.
help-sounds-queue_complete = Il file WAV riprodotto quando la coda arriva alla fine.
help-sounds-error = Il file WAV riprodotto quando qualcosa non si può fare.
help-sounds-file_exists = Il file WAV riprodotto quando un file da trasferire c'è già e ti viene chiesto che cosa fare.
help-sounds-keep_alive_sent = Il file WAV riprodotto ogni volta che a un sito viene inviato un comando di mantenimento della connessione.
help-sounds-transfer_error = Il file WAV riprodotto quando un elemento della coda non riesce.
help-sounds-schedule_start = Il file WAV riprodotto quando parte una coda pianificata.
help-sounds-schedule_end = Il file WAV riprodotto quando una coda pianificata viene fermata perché il suo tempo è scaduto.
help-sounds-search_completed = Il file WAV riprodotto quando finisce una ricerca su un server.
help-sounds-space_calculated = Il file WAV riprodotto quando è stato calcolato lo spazio usato su un server.
help-sounds-edit_uploaded = Il file WAV riprodotto quando un file modificato qui è stato rimandato al suo sito.

## Visualizzazione e modifica dei file

help-view_edit-viewer = Il programma che apre un file per visualizzarlo. Vuoto usa il programma che il sistema associa al file; "internal" usa la finestra di testo incorporata; qualsiasi altra cosa è un programma da eseguire, dove %f sta per il file.
help-view_edit-editor = Il programma che apre un file per modificarlo, scelto allo stesso modo del visualizzatore.
help-view_edit-on_save = Che cosa succede quando un file di un sito in modifica viene salvato dal suo editor: caricarlo subito, chiedere prima, oppure solo segnarlo come modificato.
help-view_edit-show_active_edits = Apre l'elenco dei file in modifica ogni volta che un file viene aperto per essere modificato.
help-view_edit-remember_history = Ricorda i file dei siti modificati di recente, così si possono riaprire dall'elenco.
help-view_edit-backup_before_upload = La prima volta che un file modificato viene rimandato al sito, conserva sul sito una copia dell'originale con un altro nome.
help-view_edit-temporary_folder = Dove vengono tenuti i file dei siti mentre sono visualizzati o modificati. Se è vuota si usa la cartella temporanea del sistema. Le copie vengono rimosse alla chiusura del programma.

## Connessione

help-connection-quality_of_service = Contrassegna i pacchetti di ogni connessione come traffico di grandi volumi di dati, così i router che ne tengono conto possono far passare prima il traffico interattivo (chiamate, giochi).
help-connection-limit_active_ports = In modalità attiva, resta in ascolto solo sulle porte dell'intervallo indicato sotto. Serve quando un firewall o un router inoltra a questo computer solo alcune porte.
help-connection-active_port_minimum = La porta più bassa usata per la modalità attiva quando l'intervallo è limitato.
help-connection-active_port_maximum = La porta più alta usata per la modalità attiva quando l'intervallo è limitato.
help-connection-active_address = L'indirizzo comunicato ai server in modalità attiva, al posto di quello di questo computer. Di solito è l'indirizzo pubblico del tuo router, quando questo computer si trova dietro un router.
help-connection-active_address_only_when_needed = Usa quell'indirizzo solo per le connessioni che un router non può correggere da solo: quelle cifrate e quelle verso una porta diversa dalla 21. Le connessioni non cifrate verso la porta 21 di solito vengono riscritte dal router.
help-connection-listing_cache_megabytes = Quanta memoria possono occupare gli elenchi delle cartelle già visitate. Quando è piena, i più vecchi vengono dimenticati.

## Ident

help-ident-enabled = Risponde alle richieste Ident su questo computer. Alcuni server gli chiedono chi si sta connettendo, e aspettano o rifiutano quando non c'è risposta.
help-ident-only_while_connecting = Risponde solo mentre è in corso una connessione, e resta chiuso per il resto del tempo.
help-ident-user = Il nome utente dato nella risposta.
help-ident-system = Il nome del sistema operativo dato nella risposta, di solito UNIX.
help-ident-port = La porta su cui il servizio resta in ascolto. Quella standard è la 113, che su molti sistemi solo un amministratore può aprire.

## Proxy

help-proxies-profiles = I server proxy attraverso cui possono passare le connessioni: SOCKS 4, 4a e 5, HTTP CONNECT e i tipi di proxy FTP di FlashFXP. Le loro password sono conservate nel vault.
help-proxies-default_profile = Il proxy usato dagli indirizzi scritti nella barra di connessione e dai siti che lasciano la scelta alle preferenze. Con Nessuno ci si connette direttamente.

## Cifratura SFTP

help-sftp-ciphers = I cifrari offerti ai server SFTP, in ordine di preferenza. I nomi che il programma non conosce vengono ignorati; con un elenco vuoto si usano quelli predefiniti.
help-sftp-macs = Gli algoritmi di integrità (MAC) offerti ai server SFTP, in ordine di preferenza.
help-sftp-no_compression_on_local_network = Non comprime le connessioni SFTP verso i server della rete locale, dove la compressione fa solo perdere tempo.

## Trasferimento

help-transfer-mode = Come vengono inviati i file: Binario li invia byte per byte, ASCII converte i fine riga dei file di testo, Automatico sceglie ASCII per i nomi di file elencati in Filtri e binario per tutto il resto.
help-transfer-smart_mode = In modalità automatica, quando un sito rifiuta un trasferimento di testo il file viene inviato di nuovo in binario, e quella connessione resta in binario.
help-transfer-on_complete = Che cosa fa il programma quando la coda è finita: niente, disconnettersi, uscire, oppure sospendere il computer, ibernarlo, terminare la sessione o spegnerlo.
help-transfer-retry_failed_before_completing = Prima di eseguire quell'azione, concede un altro tentativo ai trasferimenti non riusciti.
help-transfer-confirm_completion_action = Mostra un conto alla rovescia prima di eseguire quell'azione, così si può annullare.
help-transfer-retry_at_bottom = Un trasferimento non riuscito va in fondo alla coda prima di essere ritentato, così gli altri non restano bloccati.
help-transfer-retry_uploads = Quante altre volte viene ritentato un upload non riuscito. Con zero non si ritenta.
help-transfer-retry_downloads = Quante altre volte viene ritentato un download non riuscito. Con zero non si ritenta.
help-transfer-retry_site_to_site = Quante altre volte viene ritentato un trasferimento da sito a sito non riuscito. Con zero non si ritenta.
help-transfer-check_free_space = Prima di un download, controlla che sul disco ci sia spazio per il file, e non lo avvia quando non c'è.
help-transfer-flash_on_complete = Fa sì che la finestra richiami l'attenzione nella barra delle applicazioni quando la coda è finita.
help-transfer-remove_empty_folder_on_failure = Quando tutti gli upload in una nuova cartella non sono riusciti, rimuove la cartella che era stata creata per loro ed è rimasta vuota.
help-transfer-follow_symbolic_links = Quando si trasferisce una cartella, entra anche nelle cartelle a cui puntano i collegamenti. Se è disattivata, i collegamenti vengono tralasciati.
help-transfer-close_unused_connections = Mentre un elemento usa solo uno dei due siti connessi, chiude la connessione all'altro. Viene riaperta quando serve.
help-transfer-remove_failed_from_queue = Toglie dalla coda i trasferimenti non riusciti invece di lasciarveli segnati come non riusciti.
help-transfer-stalled_seconds = Quando non passano dati per questo numero di secondi, il trasferimento viene fermato e riavviato dal punto in cui era. Con zero si aspetta all'infinito.
help-transfer-no_mode_z_on_local_network = Non comprime i trasferimenti con i server della rete locale.
help-transfer-mode_z_level = Quanto vengono compressi i dati in MODE Z, da 1 (più veloce) a 9 (più compatto).
help-transfer-no_speed_limit_on_local_network = Non applica i limiti di velocità ai server della rete locale.
help-transfer-disk_buffer_kilobytes = Quanta parte di un download viene raccolta in memoria prima di essere scritta su disco, da 32 a 2048 KB. Con valori più grandi si scrive meno spesso.
help-transfer-measure_local_folders = Calcola la dimensione di una cartella di questo computer mentre attende in coda, così la coda può mostrare quanto c'è da inviare prima che la cartella venga aperta.
help-transfer-run_after_transfer = Un programma avviato dopo ogni file trasferito. Vuoto non avvia nulla.
help-transfer-run_after_transfer_arguments = Ciò che viene passato a quel programma; %f sta per il file trasferito.
help-transfer-caption_transfer = Il titolo della finestra durante l'upload o il download di un file. Può contenere variabili come il nome del file, la percentuale completata e la velocità.
help-transfer-caption_site_to_site = Il titolo della finestra durante un trasferimento da sito a sito.

## Filtri

help-filters-ascii = I nomi di file (con caratteri jolly, come *.txt) che la modalità automatica invia come testo.
help-filters-skiplist = Nomi che non vengono mai trasferiti: file, cartelle o entrambi, con caratteri jolly. Negli elenchi sono mostrati nel colore degli elementi saltati.
help-filters-skiplist_enabled = Applica la lista di esclusione. Se è disattivata, nulla viene saltato per via del nome.
help-filters-skip_empty_files = Non trasferisce i file da 0 byte.
help-filters-skip_empty_folders = Non crea a destinazione le cartelle che non contengono nulla.
help-filters-skipped_colour = Il colore con cui gli elenchi mostrano ciò che la lista di esclusione lascia fuori.
help-filters-skip_when = Quando si applica la lista di esclusione: a ciò che si trova dentro le cartelle in trasferimento, a ciò che scegli a mano, oppure a entrambi.
help-filters-priority = Nomi trasferiti prima del resto della loro cartella, in questo ordine: per esempio *.sfv e *.nfo per primi.
help-filters-highlights = Nomi mostrati negli elenchi con un colore proprio, con caratteri jolly.
help-filters-highlights_enabled = Applica le evidenziazioni.
help-filters-selective = Insiemi di maschere di file, ciascuno con un nome. Un trasferimento si può limitare a un insieme, così vengono inviati solo i file che corrispondono.

## Regole di trasferimento dei file

help-rules-rules = Che cosa fare quando un file è già a destinazione. Ogni regola confronta le dimensioni e le date dei due file, per un tipo di trasferimento, e dice di sovrascrivere, riprendere, saltare o chiedere. Si applica la prima regola che corrisponde.
help-rules-no_match = Che cosa fare quando nessuna regola corrisponde.
help-rules-on_error = Che cosa fare con un file il cui trasferimento non riesce: riprovare, saltarlo, oppure chiedere.
help-rules-ask_timeout_seconds = Quando il programma chiede che cosa fare con un file esistente e nessuno risponde entro questo numero di secondi, il file viene sovrascritto. Con zero si attende una risposta.
help-rules-rollback_kb = Quando si riprende un download, torna indietro di questo numero di kilobyte e li scarica di nuovo, nel caso la fine del file parziale sia danneggiata.
help-rules-resume_binary_only = Riprende solo i file trasferiti in modalità binaria. I file di testo vengono inviati di nuovo dall'inizio, perché la loro dimensione cambia da un sistema all'altro.
help-rules-request_size_and_date = Prima di ogni trasferimento, chiede al server la dimensione e la data esatte del file invece di fidarsi dell'elenco.
help-rules-preserve_date_upload = Dà ai file caricati la data che hanno su questo computer, dove il server lo consente.
help-rules-preserve_date_download = Dà ai file scaricati la data che hanno sul sito.
help-rules-preserve_date_site_to_site = Dopo un trasferimento da sito a sito, dà al file la data che ha sul sito di origine, dove la destinazione lo consente.

## Interfaccia

help-interface-theme = Scuro, chiaro, oppure quello usato dal sistema.
help-interface-panes = I due pannelli dei file affiancati oppure uno sopra l'altro.
help-interface-queue_and_status = La coda e la finestra di stato affiancate oppure una sopra l'altra.
help-interface-folder_tree = L'albero delle cartelle accanto all'elenco dei file oppure sopra.
help-interface-queue_position = La coda e la finestra di stato sotto i pannelli dei file oppure sopra.
help-interface-graph_position = Dove viene disegnato il grafico della velocità: in fondo alla finestra, sotto la finestra di stato o sotto la coda.
help-interface-list_style = Come vengono disegnati gli elenchi dei file: dettagli con tutte le colonne, solo i nomi, oppure icone grandi con righe più alte.
help-interface-break_menu_at = Quanti siti elenca il menu Collega di un pannello prima che il resto finisca sotto "Altri".
help-interface-speed_format = L'unità in cui vengono mostrate le velocità, oppure Automatico per scegliere quella più adatta.
help-interface-size_format = L'unità in cui vengono mostrate le dimensioni, oppure Automatico per scegliere quella più adatta.
help-interface-show_left_tree = Mostra l'albero delle cartelle del pannello di sinistra.
help-interface-show_right_tree = Mostra l'albero delle cartelle del pannello di destra.
help-interface-show_status = Mostra la finestra di stato.
help-interface-show_queue = Mostra la coda.
help-interface-show_raw_command_line = Mostra la riga sotto la finestra di stato in cui si possono scrivere comandi da inviare a un sito.
help-interface-show_graph = Mostra il grafico della velocità.
help-interface-log_timestamps = Mette l'ora davanti a ogni riga della finestra di stato.
help-interface-log_side_tags = Mette davanti a ogni riga della finestra di stato un'etichetta che dice a quale pannello appartiene: [L] o [R].

## Colori

help-colours-list_text = Il colore dei nomi negli elenchi dei file.
help-colours-list_background = Lo sfondo degli elenchi dei file.
help-colours-list_background_offline = Lo sfondo di un pannello non connesso.
help-colours-bar_active = Il colore del titolo del pannello attivo.
help-colours-bar_normal = Il colore del titolo dell'altro pannello.
help-colours-log_command = Nella finestra di stato, i comandi inviati.
help-colours-log_reply_left = Nella finestra di stato, le risposte del sito nel pannello di sinistra.
help-colours-log_reply_right = Nella finestra di stato, le risposte del sito nel pannello di destra.
help-colours-log_error = Nella finestra di stato, gli errori.
help-colours-log_info = Nella finestra di stato, le note del programma.
help-colours-log_queue_completed = Nella finestra di stato, la riga che dice che una coda è finita.
help-colours-log_url = Nella finestra di stato, gli indirizzi.
help-colours-log_background = Lo sfondo della finestra di stato.
help-colours-progress_existing = Nella barra di avanzamento, la parte che un file ripreso aveva già.
help-colours-progress_new = Nella barra di avanzamento, la parte trasferita ora.
help-colours-progress_blend = Mescola il colore della barra di avanzamento con quello del tema, così non risalta troppo.

## Navigazione dei file

help-file_browser-sort_local = La colonna secondo cui sono ordinati gli elenchi di questo computer quando si aprono.
help-file_browser-sort_local_descending = Ordina gli elenchi di questo computer dall'ultimo al primo.
help-file_browser-sort_remote = La colonna secondo cui sono ordinati gli elenchi dei siti quando si aprono.
help-file_browser-sort_remote_descending = Ordina gli elenchi dei siti dall'ultimo al primo.
help-file_browser-autosize_file_columns = Rende le colonne degli elenchi dei file larghe quanto il loro contenuto. Se è disattivata, mantengono la larghezza che dai loro.
help-file_browser-autosize_queue_columns = Rende le colonne della coda larghe quanto il loro contenuto.
help-file_browser-folders_first = Mostra le cartelle prima dei file, qualunque sia l'ordinamento.
help-file_browser-links_after_folders = Mostra i collegamenti a cartelle subito dopo le cartelle, invece che tra i file.
help-file_browser-full_row_select = Evidenzia l'intera riga di ciò che è selezionato, non solo il nome.
help-file_browser-grid_lines = Disegna una linea sotto ogni riga degli elenchi.
help-file_browser-tree_auto_expand = Nell'albero delle cartelle, una cartella in cui vai si apre per mostrare le cartelle al suo interno.
help-file_browser-tree_double_click = Nell'albero delle cartelle, un clic si limita a selezionare una cartella e due vi entrano. Se è disattivata, basta un clic per andarci.
help-file_browser-show_hidden_local = Mostra i file e le cartelle nascosti di questo computer. Si trova anche nel menu del tasto destro del mouse.
help-file_browser-show_hidden_remote = Mostra sui siti i file il cui nome inizia con un punto. Si trova anche nel menu del tasto destro del mouse.
help-file_browser-folders_in_selection_size = Sotto ogni elenco, conta la dimensione delle cartelle selezionate nel totale della selezione (la dimensione che l'elenco dà per la cartella in sé, non per ciò che contiene).
help-file_browser-delete_to_bin = Ciò che viene eliminato in un pannello di questo computer va nel cestino del sistema invece di essere rimosso definitivamente.

## Caratteri

help-fonts-application = La dimensione del testo di menu, pulsanti e finestre.
help-fonts-file_list = La dimensione del testo degli elenchi dei file e degli alberi delle cartelle.
help-fonts-status = La dimensione del testo della finestra di stato.
help-fonts-queue = La dimensione del testo della coda.
help-fonts-graph = La dimensione delle cifre sul grafico.

## Grafico

help-graph-clear_on_connect = Fa ripartire il grafico da zero a ogni connessione a un sito.
help-graph-monitor = Quando viene rilevata la velocità, una volta al secondo: sempre, solo durante un trasferimento, oppure solo durante la connessione.
help-graph-scale = Dove vengono scritte le cifre della scala: a sinistra, a destra, su entrambi i lati o da nessuna parte.
help-graph-no_hint = Non mostra la velocità sotto il puntatore quando passa sul grafico.
help-graph-grid = Le linee che attraversano il grafico: nessuna, piene o punteggiate.
help-graph-kind = Come viene disegnata la velocità: una linea, un'area piena, oppure un'area piena con un'ombra.
help-graph-maximum_kbps = La velocità che corrisponde alla cima del grafico. Con zero il grafico sceglie una cifra tonda al di sopra della rilevazione più alta.
help-graph-colour_transfer = Il colore della linea o dell'area della velocità.
help-graph-colour_text = Il colore delle cifre.
help-graph-colour_grid = Il colore delle linee della griglia.
help-graph-colour_border = Il colore del bordo.
help-graph-colour_graph_background = Lo sfondo del tracciato vero e proprio.
help-graph-colour_background = Lo sfondo intorno al tracciato.

## Impostazioni predefinite dei siti

help-site-list_command = Il comando che chiede a un server il contenuto di una cartella. Automatico sceglie il migliore tra quelli che il server offre: MLSD dove esiste, STAT -L su glftpd (non serve una connessione dati), altrimenti LIST.
help-site-list_parameters = Ciò che viene aggiunto al comando LIST, come -al per vedere i file nascosti. Alcuni server lo ignorano o lo rifiutano.
help-site-cache_directories = Ricorda l'elenco delle cartelle già visitate su un sito, così tornando in una di esse non lo si chiede di nuovo al server. Aggiorna lo chiede sempre.
help-site-cache_refresh_on_transfer = Quando un file arriva in una cartella mostrata da un pannello, elenca subito di nuovo quella cartella.
help-site-cache_expiry_minutes = Per quanto tempo un elenco ricordato viene considerato valido. Con zero lo si conserva fino alla fine della connessione.
help-site-character_encoding = Come vengono letti i nomi dei file del sito: UTF-8, la codifica locale a 8 bit, oppure Automatico, che chiede UTF-8 al server quando lo offre.
help-site-use_feat = Chiede al server che cosa sa fare (FEAT) dopo l'accesso. Disattivala solo per i server che vanno in errore con quel comando.
help-site-data_mode = Come vengono stabilite le connessioni dati. Passiva: è questo computer a connettersi al server, e funziona dietro la maggior parte dei router. Attiva: è il server a connettersi a questo computer.
help-site-passive_address = A quale indirizzo vanno le connessioni passive: quello annunciato dal server, l'indirizzo del sito stesso, oppure Automatico, che usa l'indirizzo del sito quando il server ne annuncia uno non raggiungibile da qui.
help-site-use_active_address = In modalità attiva, comunica a questo sito l'indirizzo impostato in Connessione al posto di quello di questo computer.
help-site-resume_support = Se su questo sito i trasferimenti interrotti si possono continuare. Automatico lo scopre dal server.
help-site-resume_uploads_with_appe = Continua un upload interrotto con il comando APPE, che aggiunge in fondo al file, invece di REST e STOR. Per i server che non accettano REST per gli upload.
help-site-pret = Annuncia ogni trasferimento con PRET prima di chiedere una connessione dati. Serve ai server con macchine separate per i trasferimenti, come DrFTPD; Automatico lo invia dove il server lo offre.
help-site-mode_z_list = Comprime gli elenchi delle cartelle (MODE Z) quando il server ne è capace.
help-site-mode_z_upload = Comprime gli upload quando il server ne è capace.
help-site-mode_z_download = Comprime i download quando il server ne è capace.
help-site-mode_z_site_to_site = Comprime i trasferimenti da sito a sito quando entrambi i server ne sono capaci.
help-site-connect_timeout_seconds = Quanto attendere la risposta del server prima di rinunciare alla connessione.
help-site-retry_delay_seconds = Quanto attendere prima di provare di nuovo a connettersi.
help-site-retry_count = Quante altre volte viene ritentata una connessione non riuscita. Con zero si rinuncia al primo insuccesso.
help-site-bind_address = L'indirizzo di questo computer da cui partono le connessioni, quando ne ha più di uno. Vuoto lascia scegliere al sistema.
help-site-ident_user = Il nome utente dato a questo sito dal servizio Ident, al posto di quello delle preferenze.
help-site-send_buffer = La dimensione del buffer di invio del sistema per le connessioni a questo sito. Predefinito lascia quella del sistema.
help-site-receive_buffer = La dimensione del buffer di ricezione del sistema per le connessioni a questo sito. Predefinito lascia quella del sistema.
help-site-keep_alive = Mentre una connessione è inattiva, invia ogni tanto un comando al sito perché non ti disconnetta per inattività.
help-site-keep_alive_command = Il comando inviato per restare connessi: NOOP, PWD, un elenco, oppure un cambio di cartella.
help-site-keep_alive_interval_seconds = Quanti secondi passano tra un comando di mantenimento della connessione e il successivo.
help-site-keep_alive_stop_after_minutes = Smette di inviare i comandi di mantenimento della connessione dopo questo numero di minuti senza fare nulla, e lascia che il sito disconnetta. Con zero non smette mai.
help-site-noop_during_transfer = Invia NOOP sulla connessione dei comandi mentre un file è in trasferimento, per i router che chiudono una connessione rimasta in silenzio durante i trasferimenti lunghi. Sconsigliato: alcuni server lo gestiscono male.
help-site-noop_during_transfer_interval_seconds = Quanti secondi passano tra quei NOOP.
help-site-secure_listing = Cifra la connessione dati degli elenchi delle cartelle, quando la connessione al sito è cifrata.
help-site-secure_transfers = Cifra la connessione dati di upload e download, quando la connessione al sito è cifrata.
help-site-secure_site_to_site = Cifra i dati che viaggiano tra due siti.
help-site-allow_clear_site_to_site = Quando nessuno dei due siti può cifrare un trasferimento da sito a sito, invia i dati in chiaro invece di rifiutare il trasferimento.
help-site-check_data_certificate = Controlla che il certificato di ogni connessione dati sia quello del sito. Disattivala solo per i server che usano un certificato diverso per i dati.
help-site-clear_command_channel = Dopo l'accesso cifrato, torna a inviare i comandi in chiaro (CCC), così un router intermedio può leggere dove vanno le connessioni dati. L'accesso e i dati restano cifrati. Un server che rifiuta mantiene tutto cifrato.
help-site-tls_ciphers = Un elenco di cifrari nella notazione di OpenSSL, per i vecchi server che ne richiedono di particolari. Impostandolo, il sito usa il supporto TLS legacy.
help-site-tls_minimum_version = La versione di TLS più vecchia accettata da questo sito. Le versioni precedenti alla 1.2 non sono più sicure e usano il supporto TLS legacy.
help-site-download_limit_kbps = La velocità massima dei download da questo sito, in KB al secondo. Con zero non c'è limite.
help-site-upload_limit_kbps = La velocità massima degli upload verso questo sito, in KB al secondo. Con zero non c'è limite.
help-site-case_conversion_upload = Cambia maiuscole e minuscole nei nomi dei file mentre vengono caricati: tutte minuscole, tutte maiuscole, iniziale maiuscola, oppure come sono.
help-site-case_conversion_download = Cambia maiuscole e minuscole nei nomi dei file mentre vengono scaricati.
help-site-case_conversion_site_to_site = Cambia maiuscole e minuscole nei nomi dei file nei trasferimenti da sito a sito.
help-site-site_to_site_method = Diretto invia i dati da un server direttamente all'altro. Indiretto li fa passare da questo computer: è più lento, ma funziona tra due siti qualsiasi.
help-site-source_uses_active_mode = Quando questo sito è l'origine di un trasferimento da sito a sito, è lui a connettersi all'altro (PORT) invece di restare in ascolto.
help-site-target_uses_passive_mode = Quando questo sito è la destinazione di un trasferimento da sito a sito, è lui a restare in ascolto (PASV) invece di connettersi.
help-site-use_skiplist = Applica la lista di esclusione a questo sito.
help-site-skiplist = Nomi saltati solo su questo sito, in aggiunta alla lista di esclusione generale.
help-site-transfer_rules = Regole di trasferimento dei file solo per questo sito, provate prima di quelle generali.
help-site-synchronized_browsing = Attiva la navigazione sincronizzata appena ci si connette a questo sito: i due pannelli entrano ed escono dalle cartelle insieme.
help-site-http_url = L'indirizzo web che corrisponde alla radice web del sito. Con questo, "Copia URL" dà l'indirizzo web dei file che si trovano sotto quella cartella.
help-site-http_root_path = La cartella del sito mostrata dall'indirizzo web qui sopra.
help-site-sftp_compression = Comprime la connessione SFTP. Aiuta sulle linee lente e fa perdere tempo su quelle veloci.
help-site-sftp_ciphers = Cifrari solo per questo sito, in ordine di preferenza, al posto di quelli delle preferenze.
help-site-sftp_macs = Algoritmi di integrità solo per questo sito, in ordine di preferenza.
help-site-sftp_server = Il programma avviato sul server per SFTP, al posto del suo sottosistema standard. Per i server in cui sftp-server si trova in una posizione insolita o va eseguito tramite sudo.
help-site-kill_ghost_logins = Quando glftpd rifiuta un accesso perché l'account è connesso troppe volte, accede di nuovo come "!user", il che fa chiudere al server le connessioni bloccate di quell'account.
