# 08 — Domande aperte e rischi

Cose non ancora decise o non ancora verificate. Ogni voce dice entro quale fase serve una risposta. Quando una voce si chiude, la decisione va in 01 e la riga si toglie da qui.

## Decisioni che spettano all'utente

| # | Domanda | Serve entro | Note |
|---|---------|-------------|------|
| A1 | Dove si compila e si prova su Windows e macOS? | Fase 10 (prima GUI usabile) | GitLab è escluso (D12) e la macchina di sviluppo è Linux. Possibilità: macchine o macchine virtuali tue; un repository pubblico con un servizio di build gratuito per l'open source; solo compilazione incrociata da Linux, che però non prova nulla. Finché non si decide, il codice viene verificato solo su Linux. |
| A2 | Dove vive il repository pubblico, e quando lo diventa? | Fase 13 | Oggi il codice è su un GitLab interno. "Open source pubblico" (D7) richiede prima o poi una sede pubblica. |
| A3 | Chi procura i file campione di FlashFXP per l'import? | Fase 12 | Servono un Windows o Wine e l'installer di FlashFXP 5.4 (commerciale, con periodo di prova). La procedura è in 07. La stessa sessione chiude molte lacune dell'inventario 04. |
| A4 | Firma del codice: si acquistano i certificati? | Fase 13 | Su Windows senza firma compare l'avviso di SmartScreen; su macOS senza notarizzazione l'app non si apre con un doppio clic. Costi indicativi: iscrizione annuale al programma sviluppatori Apple; per Windows un certificato o un servizio di firma, alcuni gratuiti per progetti open source. |
| A5 | Aggiornamento automatico: attivo, facoltativo o assente? | Fase 13 | FlashFXP ha il "Live Update". Per un client che gestisce credenziali, un aggiornamento automatico è anche una superficie d'attacco: va firmato e deve potersi disattivare. |
| A6 | Le estensioni rispetto a FlashFXP vanno tutte bene? | Fase 5 | Elencate in 04: `CPSV`, trasferimenti simultanei, relay senza file temporaneo, login `!utente`, `PRET` forzato, TLS 1.3, CLI. Sono spente di default dove cambiano il comportamento. |

## Scelte tecniche ancora da fare

| # | Questione | Serve entro | Stato |
|---|-----------|-------------|-------|
| T1 | OpenSSL 4 compila ancora TLS 1.0/1.1? | Fase 8 | Il crate `openssl-src` è alla serie 400 (OpenSSL 4.0.3). Il laboratorio ha mostrato che OpenSSL 3.5 li negozia ancora con `@SECLEVEL=0`. Se la 4 li ha tolti, il backend legacy si fissa alla serie 3.x. |
| T2 | `egui_tiles` o `egui_dock` per i pannelli agganciabili? | Fase 10 | Il prototipo usa i pannelli semplici di egui, sufficienti per la disposizione fissa. La scelta serve solo se si vogliono pannelli spostabili. |
| T3 | Database embedded: `redb` o SQLite? | Fase 6 | Proposto `redb` (puro Rust). SQLite è più ispezionabile con strumenti esterni. |
| T4 | Trascinamento di file dall'app al file manager di sistema | Fase 11 | Non supportato dalla libreria di finestre usata da egui. Alternative: "Scarica in…" e copia negli appunti. Il trascinamento *verso* l'app e tra i pannelli funziona. |
| T5 | Fuzzing dei parser | Fase 2 | Richiede la toolchain nightly di Rust e `cargo-fuzz`, non ancora installati su questa macchina. I test a proprietà (2000 casi per parser) coprono intanto l'assenza di panic. |
| T7 | Provare la modalità attiva e l'FXP con client attivo contro il laboratorio | Fase 5 | Il firewall di questa macchina scarta le connessioni dai container verso l'host, quindi un server del laboratorio non riesce a collegarsi al client. Soluzione prevista: eseguire i test da dentro la rete del laboratorio, in un container, senza toccare il firewall. |
| T6 | Font per nomi di file in cinese, giapponese, arabo | Fase 10 | I font inclusi coprono latino e cirillico. Per gli altri alfabeti si caricano i font di sistema come riserva. |

## Rischi tecnici

| # | Rischio | Perché conta | Come si riduce |
|---|---------|--------------|----------------|
| R1 | Ripresa della sessione TLS sul canale dati con rustls | ProFTPD e vsftpd, nella configurazione predefinita, rifiutano i dati se la connessione non riprende la sessione di controllo | **In gran parte risolto.** Con un unico verificatore per controllo e dati, rustls riprende la sessione di controllo su ProFTPD e vsftpd sia in TLS 1.2 sia in 1.3, in upload e in download (misurato nel laboratorio). Resta da provare contro un'istanza che il riuso lo *impone*, che il laboratorio non ha ancora |
| R2 | File troncati nei trasferimenti protetti | Chi invia dichiara successo e il file è corto (05) | **Causa trovata e corretta lato client**: chiudere il socket con dati non letti (i ticket di TLS 1.3) provoca un reset che distrugge la coda del file. LightFXP ora legge fino alla chiusura dell'altro lato prima di chiudere. Negli FXP il difetto è dei server: si evita dando il ruolo di client TLS al destinatario e si rileva con `SIZE` |
| R3 | glftpd è chiuso e ha un solo sito di distribuzione | Una versione nuova può cambiare comportamento, come la 2.17 con l'FXP verso reti private | Impronta fissata nell'immagine; prove del laboratorio rieseguite a ogni aggiornamento |
| R4 | DrFTPD provato solo in parte, su una beta | `PRET`, risposta `227` su più righe e dati su un altro host sono proprio i casi più delicati | Estendere la matrice in fase 5; un rifiuto di `SSCN ON` è ancora da spiegare |
| R5 | Voci incerte nell'inventario (33 su 535) e nomi delle chiavi di `Sites.dat` | Rischio di implementare un'opzione in modo diverso dall'originale | Una sessione con FlashFXP 5.4 (A3) |
| R6 | Verifica solo su Linux | Percorsi, permessi, portachiavi e finestre differiscono su Windows e macOS | Dipende da A1 |
| R7 | Macchina di sviluppo molto carica | Compilazioni interrotte e lente; il laboratorio compete con gli altri servizi | Compilazioni con parallelismo ridotto e staccate dalla sessione; container accesi solo per il tempo dei test (D13) |
| R8 | API di egui in rapido cambiamento | La 0.37 ha rinominato pannelli, menu e tipi rispetto alle versioni precedenti | Versione fissata in `Cargo.lock`; aggiornamenti fatti apposta, uno alla volta, con le immagini di confronto |
| R9 | Dipendenze indirette segnalate come non più mantenute | Sotto egui ci sono crate per i font (`ttf-parser`) e per D-Bus (`zvariant`, `zbus_names`) con un avviso di "non mantenuto"; sotto il server FTP dei test c'è `chrono`. Non sono vulnerabilità, ma nessuno le correggerebbe | La policy di `cargo-deny` blocca sempre le vulnerabilità e blocca il "non mantenuto" solo sulle dipendenze dirette. Le indirette si ricontrollano a ogni aggiornamento di egui. I font inclusi hanno licenze OFL e Ubuntu Font Licence, ammesse solo per quel crate |

## Aggiunte del 2026-11-30 (fase 7)

- **T8 — "Use smart mode handling when auto is selected".** La guida di FlashFXP non spiega cosa faccia. In LightFXP significa: se un sito rifiuta un trasferimento in ASCII (glftpd lo fa per gli upload), il file viene rimandato in binario e la connessione resta in binario. Da confermare con chi conosce il comportamento originale.
- **T9 — `$replace(...,1)` e `$uplowcase`.** Il quarto argomento di `$replace` è stato interpretato come "ignora maiuscole e minuscole", `$uplowcase` come "prima lettera maiuscola, il resto minuscolo". La pagina della guida che li descrive non è raggiungibile.
- **T10 — Fuso orario "Auto".** La rilevazione automatica del fuso del server (confronto tra `MDTM` e listato) non è ancora fatta: con "Auto" le date dei listati sono lette come UTC. `MLSD` e `MDTM` sono sempre UTC e non ne risentono.
- **R10 — Fine riga in ASCII.** Su Linux e macOS LightFXP converte i fine riga dei trasferimenti di testo (LF in uscita diventa CR LF, e viceversa in entrata), come fanno i client FTP su questi sistemi. FlashFXP, che esiste solo per Windows, non ha bisogno di farlo. Un file di testo con fine riga CR LF salvato su Linux torna quindi con LF dopo un giro di andata e ritorno in ASCII: è il comportamento standard, ma va detto nel manuale.

## Aggiunte del 2026-11-30 (fase 9)

- **T11 — Versione del protocollo SFTP.** FlashFXP offre Auto, 2, 3, 4, 5, 6. La libreria usata parla la versione 3, che è quella di OpenSSH e di quasi tutti i server; l'opzione è conservata nelle impostazioni ma qualunque valore porta alla 3. Le versioni 4-6 servono solo con alcuni server commerciali per Windows.
- **T12 — Cifrari e MAC SSH non disponibili.** Delle liste di FlashFXP mancano nella libreria 3DES, Blowfish, CAST, Arcfour, DES, Serpent, Twofish, IDEA e i MAC MD5, RIPEMD e UMAC: sono tutti deprecati. Un nome non disponibile in una lista viene ignorato; una lista che non ne contiene nessuno di disponibili lascia i valori predefiniti. `none` non viene mai offerto.
- **T13 — Dove stanno le chiavi private.** Finché non c'è il gestore delle chiavi (fase 11) il campo "Private key" di un sito è il nome di una chiave nel vault (`key/<nome>`) oppure il percorso di un file in formato OpenSSH. Una chiave su file protetta da passphrase si usa dalla CLI (`LIGHTFXP_KEY_PASSPHRASE`); dall'interfaccia servirà il gestore.
- **R11 — Il metodo "Indirect" non usa un file temporaneo.** FlashFXP scarica in un file temporaneo, verifica e poi carica. LightFXP passa i byte da un sito all'altro mentre arrivano: niente spazio su disco, metà del tempo, e la ripresa riparte dalla dimensione del file a destinazione. La verifica è il confronto tra byte letti, byte scritti e dimensione della sorgente. Differenza visibile: se la destinazione fallisce a metà, alla sorgente la lettura viene interrotta.
- **R12 — Una chiave host cambiata non si accetta dalla finestra.** FlashFXP chiede se accettare la chiave nuova. LightFXP mostra la chiave nuova e si ferma: per accettarla bisogna dimenticare quella vecchia nel Site Manager ("Chiave host → Dimentica"). È il comportamento di OpenSSH, e toglie la possibilità di cliccare "sì" a un'intercettazione.
- **R13 — glftpd e le porte passive.** Dopo ogni download o listato glftpd lascia la porta inutilizzabile per un minuto; con un intervallo piccolo (50 porte) e molti file piccoli risponde `425`. Il client richiede `PASV` fino a cinque volte, ma un sito che ha davvero finito le porte va configurato con un intervallo più ampio. Nel laboratorio i due glftpd hanno ora mille porte.

## Opzioni memorizzate ma non ancora applicate (2026-11-30)

Tutte le opzioni si possono vedere e modificare dall'interfaccia e vengono salvate, ma **140 su 266 non producono ancora alcun effetto**: nessuna parte del programma, fuori dalla configurazione, le legge. L'elenco è ricavato cercando ogni chiave nel codice di motore, sessioni, interfaccia e CLI, quindi è per difetto: una chiave letta ma applicata solo in parte non compare.

| Sezione | Quante | Chiavi |
|---|---|---|
| `General` | 3 di 10 | `use_last_working_folder`, `restore_queue_dialog`, `autosave_queue_on_exit` |
| `Behaviour` | 11 di 14 | `minimize_to_tray`, `tab_switches_lists`, `extended_tray_tooltip`, `activate_on_connect`, `popup_login_messages`, `start_with_transfer_status`, `remember_last_site`, `quick_connect_in_history`, `reveal_password`, `screen_reader_caption`, `single_colour_icon` |
| `Actions` | 8 di 10 | `drag_drop`, `drag_from_system`, `local_to_local`, `double_click_queue`, `enter_local`, `enter_remote`, `clipboard_monitor`, `clipboard_auto_transfer` |
| `Confirmations` | 4 di 8 | `delete_queue_items`, `exit_with_queue`, `exit_during_transfer`, `delete_saved_queue` |
| `Updates` | 7 di 7 | `check_automatically`, `check_every_days`, `channel`, `web_proxy`, `web_proxy_address`, `web_proxy_port`, `web_proxy_user` |
| `Logging` | 8 di 13 | `session_folders`, `keep_logs`, `limit_megabytes`, `uploads`, `downloads`, `site_to_site`, `successful`, `summary` |
| `Sounds` | 10 di 14 | `connection_lost`, `queue_complete`, `file_exists`, `keep_alive_sent`, `transfer_error`, `schedule_start`, `schedule_end`, `search_completed`, `space_calculated`, `edit_uploaded` |
| `ViewEdit` | 8 di 8 | `viewer`, `editor`, `on_save`, `show_active_edits`, `remember_history`, `history_includes_uploads`, `backup_before_upload`, `temporary_folder` |
| `Connection` | 3 di 8 | `quality_of_service`, `listing_cache_megabytes`, `nat_workaround` |
| `Transfer` | 11 di 25 | `confirm_completion_action`, `check_free_space`, `flash_on_complete`, `remove_empty_folder_on_failure`, `close_unused_connections`, `disk_buffer_kilobytes`, `measure_local_folders`, `run_after_transfer`, `run_after_transfer_arguments`, `caption_transfer`, `caption_site_to_site` |
| `Filters` | 3 di 11 | `skipped_colour`, `highlights`, `highlights_enabled` |
| `Interface` | 10 di 18 | `panes`, `queue_and_status`, `folder_tree`, `queue_position`, `graph_position`, `list_style`, `break_menu_at`, `show_left_tree`, `show_right_tree`, `show_graph` |
| `Colours` | 16 di 16 | `list_text`, `list_background`, `list_background_offline`, `bar_active`, `bar_normal`, `log_command`, `log_reply_left`, `log_reply_right`, `log_error`, `log_info`, `log_queue_completed`, `log_url`, `log_background`, `progress_existing`, `progress_new`, `progress_blend` |
| `FileBrowser` | 8 di 15 | `autosize_file_columns`, `autosize_queue_columns`, `full_row_select`, `grid_lines`, `tree_auto_expand`, `tree_double_click`, `folders_in_selection_size`, `delete_to_bin` |
| `Fonts` | 4 di 5 | `application`, `file_list`, `status`, `graph` |
| `Graph` | 12 di 13 | `clear_on_connect`, `monitor`, `scale`, `no_hint`, `grid`, `maximum_kbps`, `colour_transfer`, `colour_text`, `colour_grid`, `colour_border`, `colour_graph_background`, `colour_background` |
| `SiteOptions` | 14 di 61 | `cache_directories`, `cache_refresh_on_transfer`, `cache_expiry_minutes`, `strict_character_encoding`, `noop_during_transfer`, `noop_during_transfer_interval_seconds`, `clear_command_channel`, `tls_compression`, `simultaneous_transfers`, `synchronized_browsing`, `http_url`, `http_root_path`, `sftp_version`, `kill_ghost_logins` |

Come leggerlo: molte sono aspetti dell'interfaccia (colori, caratteri, grafico, albero delle cartelle, barra di sistema), altre sono intere funzioni ancora da scrivere (log su file, suoni, visualizza e modifica, aggiornamenti, monitor degli appunti, cache delle cartelle, trasferimenti simultanei, `CCC`, NOOP durante il trasferimento, programma da eseguire dopo un trasferimento, controllo dello spazio libero). `sftp_version` e `tls_compression` non avranno effetto per scelta (vedi T11 e la fase 8).
