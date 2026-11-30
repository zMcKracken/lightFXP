# 01 — Decisioni di progetto

Registro delle decisioni prese prima di scrivere codice. Ogni voce dice cosa è stato deciso, da chi, e cosa comporta. Una decisione si cambia solo aggiornando questo file.

Data: 2026-11-29.

## Obiettivo

LightFXP è una riscrittura in Rust del client FTP/FXP FlashFXP (riferimento: linea 5.4.x), utilizzabile su Windows, macOS e Linux. Deve replicare una per una le opzioni di FlashFXP, a partire da quelle che servono alla compatibilità con i server, con glftpd come primo bersaglio.

## Decisioni prese dall'utente

| # | Tema | Decisione | Conseguenze |
|---|------|-----------|-------------|
| D1 | Protocolli | FTP, FTPS (esplicito e implicito), SFTP. FXP solo tra server FTP/FTPS. | SFTP non fa FXP: tra coppie senza FXP si usa il relay attraverso il client (C4). |
| D2 | S3 | Fuori dal progetto. | Nessuna astrazione tarata su object storage. Il laboratorio Docker non include S3. |
| D3 | Toolkit GUI | egui / eframe. | Puro Rust, un solo binario. Aspetto uguale su tutti gli OS. Il trascinamento di file *dall'app verso* il file manager di sistema non è supportato da winit: va trattato come limite noto (vedi 08). |
| D4 | TLS | rustls di default; backend OpenSSL opzionale, attivabile solo sul singolo sito marcato "legacy". | Serve un'astrazione `TlsBackend` con due implementazioni. Il sito legacy mostra un avviso permanente. |
| D5 | Fedeltà UI | Stesse funzioni e stesse opzioni, interfaccia ripensata. | Non si clona il layout dei dialoghi. Ogni opzione di FlashFXP deve però esistere ed essere rintracciabile: l'inventario (04) mappa ogni opzione originale su una chiave di configurazione LightFXP. |
| D6 | Import da FlashFXP | Import completo: siti con tutte le opzioni e le password, code, comandi personalizzati, skiplist. | `Sites.dat` è risultato un INI in chiaro con password offuscate da uno XOR a chiave nota, quindi l'import è fattibile senza reverse engineering. Restano da ricavare i nomi di molte chiavi: servono file campione, non disponibili per ora, da procurare quando si arriva a quella fase (vedi 07). |
| D7 | Distribuzione | Open source pubblico. | Repository pubblico, binari per i tre OS, pacchetti, firma del codice. Dove e come si producono i binari è da decidere (vedi D12 e 08). |
| D8 | Licenza | GPL-3.0-or-later. | Tutte le dipendenze devono essere compatibili con GPLv3. Le licenze delle librerie chiave sono state verificate (vedi 03). `cargo-deny` lo impone nel controllo locale. |
| D9 | Lingue UI | Inglese, italiano, spagnolo, russo, tedesco, francese. | Tutte le stringhe passano da file Fluent dal primo giorno. L'inglese è la lingua sorgente. Il russo richiede font con cirillico e regole di plurale (Fluent le gestisce). |
| D10 | Segreti | Vault cifrato con master password, più sblocco opzionale dal portachiavi di sistema. | Modalità portabile possibile (vault su chiavetta). Il keyring conserva solo la chiave del vault, non le singole password. |
| D12 | Niente CI su GitLab | Il server GitLab è troppo piccolo: nessun test e nessuna build girano lì. I controlli si eseguono sulla macchina di sviluppo. | La pipeline aggiunta all'inizio è stata rimossa. Prima di ogni commit si esegue `cargo xtask check` (formattazione, clippy, test, traduzioni, licenze e avvisi di sicurezza). Le build per Windows e macOS non hanno ancora una sede. |
| D13 | Uso del laboratorio Docker | Si accendono solo i container che servono al test in corso e si spengono alla fine. | `cargo xtask lab up <servizi>` e `cargo xtask lab down`. Il laboratorio non resta acceso tra un lavoro e l'altro. |
| D14 | Logo e icona | Logo originale, usato anche come icona del programma. | In `assets/`. Raffigura l'FXP: due server collegati da un fascio luminoso e il client sopra che li comanda. |
| D15 | Aspetto dell'interfaccia | Il prototipo (finestra principale a due pannelli con coda e log, Site Manager con ricerca tra le opzioni, tema chiaro e scuro, icone disegnate) è approvato senza modifiche. | È la base della fase 10: si prosegue su questa disposizione. Immagini di riferimento in `logs/screenshots/`. |
| D16 | Copertura dei test | Nei test si provano tutte le opzioni di FlashFXP e le loro combinazioni. | Ogni opzione dell'inventario ha almeno un test; le opzioni che interagiscono si provano in combinazione (esaustiva per la logica pura, a matrice contro il laboratorio, a coppie dove lo spazio è grande). Un registro di copertura lo verifica. Dettagli in 09. |
| D11 | Dimensione dei file di test | Niente file enormi: per ora bastano file da 80–90 MB. | Il file più grande del laboratorio è di circa 90 MB e la maggior parte dei test usa file molto più piccoli. I file di prova si generano all'avvio del laboratorio, non entrano nel repository. La gestione di dimensioni oltre i 4 GB si verifica a livello di parser, senza trasferire dati. |
| D17 | Pacchetti senza firma | Per ora niente firma del produttore: installer `.exe` per Windows e `.dmg` per macOS non firmati. | 2026-11-30. Windows e macOS chiedono conferma alla prima apertura. La firma si aggiungerà quando ci saranno i certificati. |
| D18 | Dove si costruiscono i pacchetti | Windows su questa macchina Linux; macOS su un Mac dell'utente con uno script pronto. | `cargo xtask package windows` compila in un container Docker (compilatore MinGW e NSIS: sulla macchina `sudo` chiede la password, quindi nessun pacchetto di sistema viene installato). `cargo xtask package mac` va lanciato sul Mac: gli strumenti di Apple esistono solo lì. |
| D19 | TLS legacy nei pacchetti | Incluso. | OpenSSL è compilato dentro i programmi distribuiti, così i siti marcati come legacy funzionano senza installare altro. |
| D20 | Priorità dopo i pacchetti | Far funzionare le opzioni che oggi non hanno effetto; gli strumenti mancanti (ricerca sul server, pianificatore, visualizza e modifica); le schermate per regole e skiplist. | L'import completo da FlashFXP resta in attesa di file veri. |
| D21 | Aggiornamenti automatici | Per ultimi. | 2026-11-30. Il repository è su un GitLab interno e non c'è ancora una sede pubblica da cui scaricarli (vedi A2 in 08). Le sette opzioni restano nelle preferenze senza effetto fino ad allora. |
| D22 | Suoni e icona nell'area di notifica | Per ultimi, dopo gli strumenti. | 2026-11-30. Richiedono due librerie in più; non servono a provare il programma. |
| D23 | Pacchetto per Linux | Un pacchetto `pacman` installabile, con icona e voce nel menu delle applicazioni, da provare su Omarchy (basata su Arch). | 2026-11-30. Il comando che lo produce è `cargo xtask package linux`, su questa macchina; il pacchetto vero si costruisce **a sviluppo finito**, come chiesto. |
| D24 | Aggiornamenti: solo avviso, da GitHub | Il programma controlla le Release del repository GitHub e avvisa che c'è una versione nuova, aprendo la pagina da cui scaricarla. Non sostituisce da solo i propri file. | 2026-11-30, scelta dell'utente. Gli installer non sono firmati, quindi un aggiornamento che si installa da solo non sarebbe verificabile. Il controllo funzionerà quando il repository, o uno delle sole versioni, sarà pubblico: finché è privato la risposta è "non trovato" e viene detto. |
| D25 | Trasferimenti simultanei | L'opzione viene tolta. | 2026-11-30, scelta dell'utente. Non esiste in FlashFXP: era un'estensione di LightFXP mai realizzata. LightFXP trasferisce un file alla volta, come l'originale. |
| D26 | Opzioni che non potevano fare nulla | Tolte dal programma: versione del protocollo SFTP, compressione TLS, codifica dei caratteri rigorosa, "Include Edit and Upload in edit history", `FtpNatTrick`. | 2026-11-30, scelta dell'utente: niente interruttori che non fanno nulla. I motivi di ciascuna sono in 08. I file già salvati che le contengono si leggono ancora. |

## Decisioni prese da Claude (modificabili)

Scelte tecniche fatte senza chiedere perché hanno un default sensato. Se una non va bene, si cambia qui.

| # | Tema | Decisione | Motivo |
|---|------|-----------|--------|
| C1 | Nome | LightFXP, prefisso crate `lightfxp-`. | È il nome della cartella di progetto. |
| C2 | Motore FTP | Scritto in casa, non basato su `suppaftp`. | FXP, SSCN, CPSV, PRET, XDUPE, `STAT -l`, comandi raw, log riga per riga e le eccezioni per singolo server richiedono il controllo completo del canale di controllo. Nessuna libreria esistente li espone tutti. |
| C3 | Ordine di costruzione | Prima il motore senza interfaccia più una CLI, poi la GUI. | Il motore si prova contro i server Docker in modo automatico; la GUI arriva su fondamenta già testate. |
| C4 | Relay | Trasferimento sito-a-sito attraverso il client per le coppie senza FXP (SFTP↔FTP, SFTP↔SFTP, FXP rifiutato dal server), in streaming senza file temporaneo. | Corrisponde al metodo "Indirect (protocol independent)" di FlashFXP, che però passa da un file temporaneo. È sempre un'azione esplicita o un fallback dichiarato, mai silenzioso. |
| C5 | Lingua dei documenti | Questo piano è in italiano. Codice, commenti, messaggi di commit e documentazione pubblica del repository in inglese. | Il progetto è open source pubblico. |
| C6 | Codice unsafe | `#![forbid(unsafe_code)]` in tutti i crate di LightFXP. | L'unsafe resta confinato nelle dipendenze verificate. |
| C7 | Persistenza | Impostazioni e siti in TOML leggibile; segreti nel vault; coda, statistiche, cache e chiavi host in un database embedded. | I file di testo si possono controllare e versionare; i dati voluminosi no. |
| C9 | Estensioni | LightFXP aggiunge alcune funzioni che FlashFXP non ha (`CPSV`, trasferimenti simultanei, TLS 1.3, login `!utente` su glftpd, CLI). Sono elencate in 04 e sono spente di default dove cambiano il comportamento. | "Copiare tutte le opzioni" è il minimo, non il massimo: servono alla compatibilità con glftpd. |
| C8 | Backend legacy nei binari ufficiali | Il backend OpenSSL è compilato nei binari rilasciati ma inattivo finché un sito non lo richiede esplicitamente. | Senza, la "massima compatibilità" richiederebbe a ogni utente di ricompilare. |

## Fuori ambito

- Storage S3 e altri protocolli cloud.
- WebDAV, FTP su HTTP.
- Funzioni server (LightFXP è solo client; l'unico componente in ascolto è il server IDENT opzionale e la porta dati in modalità attiva).
- Clonazione pixel per pixel dei dialoghi di FlashFXP.
