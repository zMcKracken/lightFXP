# 06 — Roadmap

Le fasi sono in ordine di dipendenza. Ogni fase ha un criterio "fatto quando" verificabile: non si passa alla successiva finché non è soddisfatto. La taglia (S, M, L, XL) indica il peso relativo, non una durata.

La prima versione utilizzabile da riga di comando arriva alla fine della fase 5 (FXP tra due glftpd). La prima versione utilizzabile con interfaccia arriva alla fine della fase 10.

## Stato al 2026-11-30

| Fase | Stato |
|------|-------|
| 0 Fondamenta | Fatta |
| 1 Laboratorio Docker | Fatta: nove servizi, verificati dalla copia nel repository |
| 2 Protocollo puro | Parser di risposte, righe, indirizzi dati, `FEAT`, listati (Unix, DOS, MLSD) e XDUPE fatti, con test a proprietà. Mancano il rilevamento del tipo di server, gli adattamenti emersi dal laboratorio e il fuzzing |
| 3 Sessione FTP | In chiaro e in modalità passiva funziona contro i cinque server del laboratorio: login, negoziazione, listato nei tre modi, upload, download, ripresa del download, comandi di base e diretti. Fatte anche la modalità attiva (`PORT`/`EPRT`, intervallo di porte, IP annunciato, controllo di chi si collega), la ripresa dell'upload con `REST`+`STOR` o con `APPE`, il tipo ASCII e l'invio di `TYPE` solo quando cambia. Mancano l'interruzione di un trasferimento in corso e l'anti-idle. La modalità attiva è provata solo contro il server interno ai test: dal laboratorio non si può, perché il firewall di questa macchina blocca le connessioni dai container verso l'host |
| 4 FTPS | TLS esplicito (`AUTH TLS` e `AUTH SSL`) e implicito, TLS 1.2 e 1.3, `PBSZ`/`PROT` con listati e trasferimenti cifrati indipendenti, certificati verificati con radici di sistema o aggiuntive e approvazione per impronta, ripresa della sessione sul canale dati: funziona contro i cinque server. Mancano `CCC`, i certificati client, l'istanza che impone il riuso e il backend OpenSSL per i siti legacy (fase 8) |
| 5 FXP | L'orchestratore trasferisce da sito a sito in chiaro e cifrato, sceglie chi fa da client TLS (il destinatario ogni volta che può), prova lo scambio dei ruoli se rifiutato, riprende da un offset, e dichiara successo solo con la risposta del destinatario e la dimensione giusta. La matrice del laboratorio passa per intero: 80 celle tra cinque server, più DrFTPD e un file da 90 MB tra due glftpd cifrato. Mancano XDUPE nella coda, il sondaggio dell'avanzamento e il metodo indiretto |
| 6 Impostazioni, siti, vault | Ogni opzione dell'inventario 04 ha una chiave tipizzata con il suo valore predefinito (un test legge l'inventario e fallisce se un'opzione non ha una chiave, o una chiave non dichiara da quale opzione viene). Opzioni per sito a tre livelli (globale, gruppo, sito) con ereditarietà. Regole di trasferimento, skiplist, maschere (anche `rx:`), trasferimento selettivo ed evidenziazioni come logica pura. Rubrica dei siti con gruppi annidati, più indirizzi per sito (bouncer), segnalibri, comandi di login, certificati approvati, cronologia della connessione rapida. Vault con Argon2id e XChaCha20-Poly1305, verificato con un vettore prodotto da OpenSSL e da un'implementazione indipendente; cambio della master password. File salvati in modo atomico con copia della versione precedente; cartella dati esplicita (`--data-folder`, `LIGHTFXP_HOME`), portabile (`portable.txt` accanto al programma) o per utente. Il motore si collega a partire da un sito salvato: indirizzi provati in sequenza, tentativi ripetuti e interrompibili, `ACCT`, comandi di login, cartella remota, indirizzo locale e buffer TCP. Il Site Manager dell'interfaccia lavora sulla rubrica vera. Comandi personalizzati in `commands.toml` con token, funzioni, gruppi `{ a / b }`, comandi con script e un insieme di partenza per glftpd. La master password può essere affidata al portachiavi del sistema (Keychain, Credential Manager, Secret Service): è una scelta esplicita nella finestra della master password, provata dal vivo su questa macchina. **Fatta** |
| 7 Motore: coda e regole | La coda è il cuore del motore: trasferimenti di file e cartelle, cancellazioni, rinomine e comandi, lavorati dall'alto uno alla volta. Le cartelle si aprono quando vengono raggiunte (file della lista di priorità per primi), una cancellazione aspetta i trasferimenti di ciò che cancella. Per ogni file: skiplist, file vuoti, trasferimento selettivo, conversione del nome, ASCII o binario, regole sui file esistenti (sovrascrivi, salta, riprendi con rollback, rinomina, chiedi con attesa), azione dopo un errore, tentativi separati per upload, download e sito-a-sito con spostamento in fondo alla coda, verifica della dimensione, data del file conservata (`MFMT`). Avvio, arresto dopo l'elemento corrente, interruzione che conserva la parte arrivata e la connessione, modifica della coda mentre lavora, riconnessione automatica, keep-alive, limiti di banda per sessione e per sito, azione a fine coda. X-DUPE di glftpd: i file che il sito dichiara di avere già escono dalla coda senza essere tentati. La coda si salva mentre cambia e, dopo l'uccisione del processo, riprende dal punto esatto senza ripetere né perdere nulla. `lightfxp queue run file`. Mancano: sincronizzazione con controllo dello spazio libero, NOOP durante il trasferimento, programma da eseguire a fine trasferimento, trasferimenti simultanei, azioni di spegnimento del computer a fine coda |
| 8 Rete avanzata e TLS legacy | In corso. Fatti i proxy: SOCKS 4, SOCKS 4a, SOCKS 5 (anche con password), HTTP CONNECT (anche con autenticazione Basic) e gli undici tipi di proxy FTP di FlashFXP; passano per il proxy anche le connessioni dati, e con SOCKS anche la modalità attiva (`BIND`). Il laboratorio ha ora un contenitore con proxy veri (OpenSSH, microsocks, tinyproxy, ftp-proxy) e, sulla porta 2121 di ProFTPD e vsftpd, server che pretendono il riuso della sessione TLS sul canale dati: soddisfatti per nove trasferimenti consecutivi con TLS 1.3 e 1.2. Fatto anche MODE Z: listati, upload, download e sito-a-sito compressi dove il server lo consente, per tipo di trasferimento come in FlashFXP, non in rete locale se le preferenze lo dicono, con ripiego senza compressione se un trasferimento compresso fallisce. Fatti anche: il server IDENT (sempre attivo o solo durante la connessione, con l'utente del sito), IPv6 con `EPSV`/`EPRT`, e il backend OpenSSL per i siti marcati come legacy, in un crate a parte (`lightfxp-legacy-tls`): TLS 1.0, 1.1 e 1.2 con cifrari vecchi, stesso controllo dei certificati, riuso della sessione sul canale dati. Il sito legacy del laboratorio si raggiunge solo così e il backend predefinito lo rifiuta con un errore chiaro: il criterio della fase è soddisfatto. Mancano `CCC`, l'autenticazione Digest per il proxy HTTP, il NOOP durante il trasferimento e la modalità attiva attraverso SOCKS provata contro un proxy vero |
| 9 SFTP e relay | Un crate nuovo, `lightfxp-sftp`, su russh e russh-sftp: accesso con password, con chiave privata (anche protetta da passphrase, e con la password come ripiego quando la chiave è rifiutata, come in FlashFXP), con l'agente SSH (Pageant o l'agente di Windows, `SSH_AUTH_SOCK` altrove) e con richiesta interattiva della password; listati, trasferimenti con ripresa nei due sensi, rinomina, cancellazione, date; comandi di shell e server SFTP personalizzato; cifrari, MAC e compressione scelti per sito o dalle preferenze; proxy, indirizzo locale, dimensione dei buffer. Una chiave host mai vista ferma la connessione e viene mostrata per essere accettata; una chiave diversa da quella accettata **blocca** la connessione e non si accetta con un clic: va dimenticata apposta nel Site Manager. Nel motore una connessione è ora FTP o SFTP con le stesse operazioni (modulo `link`): coda, regole, ripresa, cancellazioni, rinomine e comandi funzionano uguali. Tra un sito SFTP e uno FTP, o tra due FTP con "Site to site method: Indirect", i byte passano da questo computer senza toccare il disco (relay); la destinazione non viene interpellata finché la sorgente non ha dato qualcosa, così una sorgente che rifiuta non lascia file vuoti. Indirizzi `sftp://` nella connessione rapida e nella CLI (`--host-key`, `--key`). Il criterio della fase è soddisfatto: release identica dopo SFTP → glftpd e glftpd → SFTP, relay interrotto e ripreso, chiave cambiata che blocca. Mancano: il gestore delle chiavi (fase 11; per ora il campo "Private key" accetta anche il percorso di un file), le versioni 4-6 del protocollo SFTP (la libreria parla la 3, quella di OpenSSH), i cifrari e i MAC di FlashFXP che la libreria non ha (3DES, Blowfish, CAST, Arcfour, MD5, RIPEMD), la sezione SFTP completa del Site Manager |
| CLI | `lightfxp ls`, `get`, `put`, `fxp`, `raw` funzionano contro i server veri, con indirizzi `ftp://`, `ftpes://`, `ftps://`, approvazione dei certificati per impronta e dialogo con `-v` |
| 10 GUI | Site Manager vero: albero di gruppi e siti, creazione, modifica, duplicazione, eliminazione, ricerca tra le opzioni, opzioni ereditate mostrate come "Globale (valore)", domanda sulle modifiche non salvate secondo le preferenze, creazione e sblocco del vault, richiesta della password del sito al momento della connessione, certificato approvato ricordato con il sito. L'interfaccia approvata è collegata al motore: connessione rapida dalla barra (indirizzi `ftp://`, `ftpes://`, `ftps://`), pannello locale e pannello remoto o due remoti, navigazione con doppio clic e percorso digitato, trasferimento dei file selezionati (download, upload, da sito a sito cifrato), coda con avanzamento, log del dialogo, domanda sul certificato sconosciuto con impronta. Provata dal vivo con due glftpd: immagine in `logs/screenshots/live-fxp-glftpd.png`. Fatti anche il menu contestuale dei pannelli (trasferisci, accoda, elimina, rinomina, nuova cartella, aggiorna), con conferma dell'eliminazione secondo le preferenze, e la riga dei comandi diretti sotto il log. Nel motore eliminare, rinominare o spostare e creare cartelle sono operazioni immediate su un pannello, locale o remoto, FTP o SFTP, senza passare dalla coda. Mancano alcuni menu ancora inerti e il trascinamento |
| 11 GUI: tutte le opzioni | In corso. **Ogni opzione dell'inventario è ora raggiungibile dall'interfaccia.** La configurazione descrive da sé ogni sua opzione (nome, etichetta di FlashFXP, tipo: casella, numero, testo, elenco, scelta tra alternative) e due schermate la disegnano: la finestra Preferenze, con le 21 sezioni di FlashFXP, la ricerca su tutte le opzioni, OK/Annulla/Applica e il ripristino dei valori predefiniti per sezione; e il Site Manager, che oltre alle righe scritte a mano mostra tutte le altre opzioni per sito con l'ereditarietà "Globale (valore)", più la nuova scheda SFTP. Un'opzione aggiunta alla configurazione compare da sola in entrambe, e un test fallisce finché non ha un'etichetta in tutte e sei le lingue (417 etichette nuove per lingua). Le modifiche si applicano subito a motore, lingua e tema. I profili proxy hanno un editor dedicato (nome, i quindici tipi di FlashFXP, indirizzo, porta, utente, "chiedi la password alla connessione", proxy predefinito): la password digitata va nel vault e mai nel file delle impostazioni, e un proxy che la chiede la domanda una volta per esecuzione. Regole di trasferimento, skiplist ed evidenziazioni hanno un editor a righe: colonne con scelte tradotte, pulsanti per aggiungere, togliere e spostare (conta l'ordine: vince la prima riga che corrisponde), selettore del colore per le evidenziazioni. Restano modificabili solo come testo le regole e la skiplist proprie di un sito e gli insiemi di trasferimento selettivo. Fatto il gestore delle chiavi (Siti > Gestore chiavi): genera chiavi Ed25519, ECDSA P-256/384/521 e RSA, importa file OpenSSH, PuTTY e PKCS#8 sbloccandoli con la loro passphrase, mostra la chiave pubblica da copiare sul server, elimina; le chiavi stanno nel vault, cifrate, e un sito le indica per nome. Fatti anche i log su file e un primo blocco di opzioni dell'interfaccia (ordinamento, formati, orari nel log, pannelli visibili): l'elenco di ciò che ancora non ha effetto è in 08. Fatti i comandi personalizzati nel menu Comandi: sottomenu, domande all'utente prima dell'esecuzione, comandi che lavorano sugli elementi selezionati, più righe tenute insieme, `Delay`, `List`, `&cd`, `&switch`, un editor per aggiungerli, modificarli e toglierli; una nuova installazione parte con il set per glftpd. `&window` e `&list` vengono segnalati nel log come non ancora disponibili; le scorciatoie da tastiera sono memorizzate ma non ancora attive. Fatti due strumenti: "Confronta cartelle" (seleziona in ogni pannello ciò che l'altro non ha o ha con dimensione diversa; è anche il passo `Compare` dei comandi) e la navigazione sincronizzata (entrare in una cartella o risalire in un pannello fa lo stesso nell'altro, se ha una cartella con quel nome; attivabile dal menu o dall'opzione del sito). Un sito che offre solo cifratura obsoleta (vecchie versioni di TLS, oppure TLS 1.2 con soli cifrari CBC come certi DrFTPD) non si ferma più su "handshake failed": il rifiuto viene riconosciuto e il programma chiede se collegarsi con il backend legacy; la risposta resta con il sito (versione minima del protocollo nel Site Manager), vale per la sola connessione se l'indirizzo è stato digitato, e dalla riga di comando corrisponde a `--legacy-tls`. Fatta l'opzione "Kill ghost logins" di glftpd: a un rifiuto per troppi accessi contemporanei si riprova come `!utente`, che fa chiudere al server le connessioni ferme di quell'account. Nei pannelli dei file: la riga `..` in cima alla lista porta alla cartella superiore (doppio clic), dove ce n'è una; ogni pannello ha un pulsante "Collega" con i siti salvati (per gruppo), "File di questo computer", "Disconnetti" e la Gestione siti, così si collega un sito anche nel pannello che mostra il computer e con un sito per parte si fa FXP (la cartella locale di un sito non prende più il posto di un altro sito già aperto di fianco); dal tasto destro, anche nello spazio vuoto sotto le righe, "Mostra i file nascosti" accende e spegne i nomi che iniziano con un punto, separatamente per il computer (opzione di FlashFXP, ora applicata anche alla lista) e per i siti (opzione nuova, accesa in partenza). Fatta la finestra Aiuto > Informazioni: logo, versione, autore, licenza. Applicate anche "Enter Key" per la lista locale e per quella remota (accoda o trasferisci; le altre azioni arrivano con visualizza e modifica) e "Reveal password when selecting password field". La coda si gestisce dall'interfaccia: righe selezionabili, menu del tasto destro (rimuovi, sposta in cima/su/giù/in fondo, apri la cartella di origine o di destinazione, riprova, segna come non riuscito, riprova o rimuovi tutti i non riusciti, svuota), domande secondo "Confirmations: Delete queue items" e "Clear queue", doppio clic secondo "Double Click > Queue List". Applicate "Remember last used site in Site Manager" e "Use last working folder" (ricordati in `remembered.toml`, che non contiene segreti). Fatto "Copy URL" dal tasto destro sui file di un sito, con la mappatura HTTP del sito; l'indirizzo non contiene mai utente o password. Nel motore: cache delle cartelle visitate in un pannello ("Cache directories", scadenza in minuti, megabyte massimi; "Refresh on file transfer" rielenca subito il pannello che mostra la cartella in cui arriva un file; ciò che il programma stesso cambia non viene mai mostrato com'era), "Remove empty folder on upload failure" (solo quando nessun altro elemento in coda è diretto a quella cartella) e il programma da avviare dopo ogni file trasferito (`[run]`, senza passare da una shell). Fatto il primo strumento mancante, "Trova file sul server" (Strumenti): nome con maschere, cartella di partenza, tipo, dimensione minima e massima, profondità, collegamenti a cartelle, data di modifica (ultimi giorni o mesi, oppure tra due date); i risultati compaiono mentre la ricerca procede, si può fermare, e da lì si va alla cartella, si accoda o si trasferisce verso l'altro pannello. Non c'è ancora "Set File Date/Time" sui risultati. Fatto il pianificatore della coda ("Schedule At..", dai menu Coda e Strumenti): giorno e ora di avvio sull'orologio del computer, azione a trasferimento completato per quella esecuzione, arresto se non è completata entro un certo momento; la pianificazione in vigore è mostrata nella barra in basso; il programma deve essere in esecuzione. Le attività ricorrenti con file di coda di FlashFXP (basate sul pianificatore di Windows) non ci sono: per quelle c'è `lightfxp queue run` da usare con cron o con il pianificatore del sistema. Il log di stato mostra ora l'ora locale. È pronto il comando per il pacchetto Linux (`cargo xtask package linux`), che verrà eseguito a sviluppo finito. Fatto "Visualizza" e "Modifica" (tasto destro su un file, e come azione del doppio clic o del tasto Invio): un file del computer si apre dov'è; un file di un sito viene scaricato in una cartella temporanea, aperto con il programma delle preferenze (quello del sistema se vuoto, la finestra interna con `internal`, oppure un programma indicato) e, se modificato, tenuto d'occhio: al salvataggio viene caricato, chiesto o solo segnato come dicono le preferenze, con copia di sicurezza dell'originale al primo caricamento se richiesta. Strumenti > "File in modifica" elenca i file aperti e quelli modificati in precedenza. "Include Edit and Upload in edit history" resta senza effetto: il significato esatto in FlashFXP non è documentato. Fatto "Spazio usato sul server" (Strumenti): file, cartelle e dimensione totale sotto una cartella del sito, e lo stesso per ogni cosa che contiene, dalla più pesante; profondità e collegamenti come nella ricerca, di cui usa il motore. Non c'è "List directories recursively" (`LIST -R`): le cartelle vengono elencate una per una. **Gli strumenti che mancavano sono tutti fatti**. Funzionano ora le voci Coda > "Salva coda" (con un nome, nella cartella `queues` dei dati) e "Carica coda" (elenco delle code salvate, comprese quelle importate da FlashFXP, con eliminazione); all'avvio la coda rimasta viene proposta ("Display restore queue dialog on startup") invece di essere rimessa senza chiedere; "Auto save queue on exit" scrive la coda prima che la finestra si chiuda, e con entrambi i salvataggi automatici spenti la coda non viene conservata. Applicate "Taskbar Caption" (titolo della finestra durante i trasferimenti, con tutte le variabili), "Screen reader friendly taskbar caption", "Activate window on connect", "Pop up window for login messages" e "Show confirmation" prima dell'azione di fine coda; le azioni di fine coda che riguardano il sistema (spegni, disconnetti l'utente, iberna, sospendi) ora vengono eseguite, ma solo dal programma vero: i test non possono spegnere nulla. **Corretto un difetto**: un trasferimento interrotto mentre il programma stava ancora elencando la cartella o chiedendo la connessione dati lasciava risposte non lette sulla connessione di controllo, e il trasferimento successivo falliva; ora la connessione conta le risposte attese e le legge prima di essere riusata. Applicate le opzioni di disposizione ("Layout: Main", "Layout: Queue / Status", "Position: Queue / Status"), "Grid lines", "Full row select", i colori "Status Window: Queue Completed" e "URL" e "Transfer Progress bar: Blend with window theme". Applicate "Network friendly QoS", `DiskBuffer`, "Close unused server connections during transfer", le dimensioni dei caratteri (applicazione, liste, stato, coda: si usa la dimensione, non il nome del carattere), "Auto size file list columns" e "Auto size queue list columns", e il totale della selezione sotto ogni lista con `CDiT`. Fatto il grafico dei trasferimenti con tutte le sue opzioni (osservazione, scala, griglia, tipo, valore massimo, sei colori, carattere, posizione in basso o sotto lo stato o sotto la coda, pulizia alla connessione, suggerimento sotto il puntatore); il menu Visualizza accende e spegne finestra di stato, coda, riga dei comandi diretti e grafico. Fatto il trascinamento: una riga (con il resto della selezione) si porta da un pannello all'altro e viene trasferita o accodata ("Drag Drop"), spostata o copiata tra due cartelle del computer ("Local to Local"); file e cartelle lasciati cadere sulla finestra dal gestore file del sistema vanno al pannello su cui cadono ("Drag drop from Explorer"). Il trascinamento *dalla* finestra verso il sistema resta escluso (T4). La barra di avanzamento segna la parte che un file ripreso aveva già ("Existing Progress"). Applicate "Use single color application icon" (se spenta, l'icona della finestra porta un pallino che dice cosa fa il programma: rosso scollegato, arancione in connessione, blu collegato, verde in trasferimento; si vede dove il sistema prende l'icona dal programma, cioè Windows e X11, non su Wayland né nel Dock di macOS), "Start with transfer status" (la finestra di stato ha due viste, sessione e trasferimenti, e l'opzione sceglie quella di partenza), "Display: List Icons" (dettagli, solo nomi, righe alte) e "Break menu at" (i siti oltre quel numero nel menu "Collega" vanno sotto "Altro"). Fatto l'albero delle cartelle (Visualizza > "Albero delle cartelle a sinistra / a destra"): accanto alla lista oppure sopra ("Layout: Folder Tree"), mostra la strada fino alla cartella del pannello e le cartelle già viste; un clic porta alla cartella, oppure la sceglie soltanto e ne servono due ("Double click to change folder"); la cartella raggiunta si apre da sola con "Auto expand folders". L'albero non interroga mai il sito per conto suo: conosce solo ciò che le liste hanno già mostrato (immagine in `logs/screenshots/tree-dark-it.png`). Fatto il monitor degli indirizzi copiati ("URL Clipboard Monitor", acceso, spento o come era stato lasciato; si accende e spegne da Strumenti): un indirizzo `ftp://`, `ftpes://`, `ftps://` o `sftp://` copiato in qualunque programma viene raccolto; il pannello che è già su quel sito, o uno che non mostra alcun sito, va alla cartella e il file viene accodato verso l'altro pannello, oppure trasferito subito con "Auto Transfer"; se entrambi i pannelli sono su altri siti il programma chiede prima. Gli appunti vengono letti circa una volta al secondo solo dal programma vero e solo a monitor acceso; di ciò che non è un indirizzo resta soltanto un'impronta per riconoscere una copia nuova; una password nell'indirizzo non viene mai mostrata né scritta nel log. Su Wayland serve il protocollo data-control del compositore (Hyprland lo ha): la lettura reale degli appunti non è coperta dai test automatici e va provata a mano. Applicate `app.browser.delete.recycle` (ciò che si elimina nel pannello del computer va nel cestino del sistema, intero, e la domanda di conferma lo dice; se il cestino non può riceverlo l'elemento resta dov'è e viene detto il motivo; con l'opzione spenta l'eliminazione è definitiva; riguarda le eliminazioni chieste nel pannello, non quelle che la coda fa dopo uno spostamento) e `DirSizeWorker` (una cartella del computer messa in coda viene pesata a parte, seguendo o no i collegamenti come farà il trasferimento, e la sua dimensione compare nella coda prima che venga aperta). Il cestino vero è dato solo al programma vero: i test usano un cestino finto, quindi lo spostamento nel cestino del sistema va provato a mano. Applicate le due opzioni di protocollo rimaste di FlashFXP. "Send NOOP command during transfer": mentre un file si muove, sul canale dei comandi parte un `NOOP` a ogni intervallo (`SKAI`, 45 secondi se non impostato), anche nell'attesa dell'esito di un upload e sui due lati di un trasferimento tra siti; le risposte ai `NOOP` non vengono scambiate per l'esito del trasferimento, qualunque cosa faccia il server (nel laboratorio: glftpd risponde subito, ProFTPD, vsftpd e DrFTPD rispondono a trasferimento finito, Pure-FTPd risponde `500` durante il trasferimento e prosegue). "After login use Clear Command Channel" (`CCC`): dopo l'accesso cifrato, e dopo aver chiesto la protezione dei dati, i comandi tornano in chiaro sulla stessa connessione, così un router può leggere dove vanno le connessioni dati; accesso e dati restano cifrati; un server che rifiuta resta tutto cifrato. Nel laboratorio `CCC` è accettato da ProFTPD (TLS 1.2, 1.3 e implicito) e Pure-FTPd, rifiutato da glftpd, vsftpd e DrFTPD. Con il backend TLS legacy `CCC` non è stato provato. Fatti i suoni (D22): con "Enable Sound Events" acceso, ognuno dei tredici eventi di FlashFXP fa suonare il file WAV scelto nelle preferenze: connessione, disconnessione (solo di un pannello che era davvero su un sito), connessione persa, coda completata, errore, file già esistente, keep-alive inviato, errore di trasferimento, inizio e fine di una pianificazione, ricerca sul server terminata, spazio usato calcolato, file modificato ricaricato. Il dispositivo audio viene aperto solo al primo suono; un file mancante o non valido viene ignorato in silenzio. Nel motore ci sono due eventi nuovi, "connessione persa" e "keep-alive inviato". Fatta l'icona nell'area di notifica (D22): con "Minimize to system tray" una finestra minimizzata lascia la barra delle applicazioni per un'icona, e un clic sull'icona (o "Mostra LightFXP" nel suo menu) la riporta in primo piano; "Esci" nel menu chiude passando dalle stesse domande di sempre; "Extended taskbar tray tooltip window" aggiunge al nome del programma ciò che si sta trasferendo e quanti elementi aspettano. La finestra viene messa via solo se il desktop ha davvero un'area di notifica (su Linux viene chiesto via D-Bus, e se l'area sparisce la finestra torna): senza icona nulla potrebbe riportarla. **Limite di Wayland**: lì un programma non viene avvisato quando la finestra è minimizzata e non può nasconderla affatto, quindi l'icona resta sempre presente finché l'opzione è accesa, dice cosa succede, e un clic porta la finestra in primo piano; la finestra resta dove la tiene il desktop. Sul desktop di sviluppo (Omarchy con quickshell) non c'è alcuna area di notifica attiva, quindi lì l'opzione non mostra nulla. **Corretto un difetto emerso da questa prova**: su Wayland una finestra non visibile (altra area di lavoro) non viene ridisegnata, e il programma faceva dentro il disegno anche il lavoro che non disegna nulla; le notizie del motore, le azioni di fine coda, i suoni, il monitor degli indirizzi e il controllo dei file in modifica restavano fermi finché non si tornava a guardare la finestra. Ora quel lavoro gira anche quando la finestra non viene disegnata. Restano le opzioni senza effetto elencate in 08 |
| 12 Import da FlashFXP | In corso, con ciò che è documentato. Si importano i siti di `Sites.dat` e le connessioni rapide di `Quick.dat` (nome, gruppi anche annidati, indirizzo, porta, utente, password decodificata con lo schema pubblico e spostata nel vault) e le code salvate `.fqf` (file e cartelle, collegate ai siti importati per gruppo e nome). Dalla CLI (`lightfxp import flashfxp <cartella>`, con `--dry-run` per la sola anteprima) e dall'interfaccia (Siti > Importa siti). I file di FlashFXP non vengono mai modificati; un sito già presente non viene sostituito; un file protetto dalla password dell'applicazione viene riconosciuto e spiegato; nessuna password compare mai nei messaggi. **Ogni impostazione non ancora compresa viene contata per nome e riportata, non indovinata**: basta il rapporto di un'installazione vera per sapere quali nomi di chiave restano da mappare. Il tipo di connessione non è tra le chiavi documentate: la porta 22 diventa SFTP, la 990 FTPS implicito, il resto FTP semplice da correggere a mano. Mancano, perché servono i file campione: le altre opzioni per sito, `FlashFXP.ini`, segnalibri, skiplist, evidenziazioni, comandi, statistiche, le azioni nelle code, i backup `.fbk` e gli export `.ftp`. Lo schema delle password è verificato solo contro sé stesso e un esempio calcolato a mano dal codice pubblicato, non contro un file vero || 13 Rilascio | Iniziata, senza firma (decisione D17). **Windows**: `cargo xtask package windows` compila i due programmi per Windows a 64 bit dentro un container Docker (MinGW-w64, OpenSSL incluso per i siti legacy) e produce un installer NSIS di 13 MB in `target/package/`, che installa per il solo utente corrente senza chiedere diritti di amministratore, con voce nel menu Start, disinstallazione e le sei lingue. Provato sotto Wine: installazione e disinstallazione silenziose; un file di 3 MB caricato su glftpd in TLS e riscaricato identico con il programma a riga di comando; interfaccia grafica avviata con Vulkan e con OpenGL. Con DirectX 12 sotto Wine l'interfaccia si chiude per un limite del compilatore di shader di Wine: su Windows vero è il motore predefinito e non è ancora stato provato; `--renderer vulkan` o `--renderer gl` scelgono un altro motore. **macOS**: `cargo xtask package mac` va lanciato su un Mac e produce `LightFXP.app` in un `.dmg` per il processore di quel Mac, con sigillo ad hoc (non una firma): scritto ma mai eseguito, perché qui non c'è un Mac. Mancano: prova su Windows e macOS veri, firma e notarizzazione, pacchetti Linux, aggiornamento automatico, manuale |
Fuori sequenza, su richiesta: logo e icona (`assets/`).

## Riepilogo

| Fase | Titolo | Taglia | Dipende da |
|------|--------|--------|------------|
| 0 | Fondamenta del repository | S | — |
| 1 | Laboratorio Docker | M | 0 |
| 2 | Protocollo puro e parser | M | 0 |
| 3 | Sessione FTP in chiaro e CLI | L | 1, 2 |
| 4 | FTPS | L | 3 |
| 5 | FXP e compatibilità glftpd | XL | 4 |
| 6 | Impostazioni, siti, vault | M | 3 |
| 7 | Motore: coda e regole | L | 5, 6 |
| 8 | Rete avanzata e TLS legacy | L | 4, 6 |
| 9 | SFTP e relay | M | 7 |
| 10 | GUI: base | XL | 7 |
| 11 | GUI: tutte le opzioni e gli strumenti | XL | 8, 9, 10 |
| 12 | Import da FlashFXP | L | 6, 11 |
| 13 | Rilascio 1.0 | M | 11, 12 |

Le fasi 6, 8 e 9 possono procedere in parallelo alla linea principale 3 → 4 → 5 → 7 → 10.

---

## Fase 0 — Fondamenta del repository

- Workspace Cargo con i crate vuoti elencati in 02, edition 2024, lint comuni, `forbid(unsafe_code)`.
- `LICENSE` (GPL-3.0-or-later), intestazioni SPDX, `README`, `CONTRIBUTING`, `SECURITY.md`.
- `deny.toml` con l'elenco delle licenze ammesse; `rustfmt.toml`; `clippy` senza avvisi.
- Controllo locale `cargo xtask check`: formattazione, clippy, test, traduzioni, `cargo-deny`. Nessuna pipeline su GitLab (decisione D12).
- `xtask` con i primi comandi.
- Struttura `locales/` con le sei lingue e il controllo delle chiavi mancanti.

**Fatto quando:** `cargo xtask check` passa su Linux. La verifica su Windows e macOS è rinviata finché non c'è una macchina o un servizio su cui eseguirla (vedi 08).

## Fase 1 — Laboratorio Docker

Dettagli in 05.

- `lab/compose.yaml` con due istanze glftpd, più ProFTPD, Pure-FTPd, vsftpd, un server SFTP OpenSSH e, se la ricerca lo conferma fattibile, drftpd e un server FTPS volutamente legacy.
- Autorità di certificazione di prova e certificati generati da `xtask lab certs`.
- Utenti, cartelle e file di prova creati in modo non interattivo e ripetibile.
- Rete con indirizzi fissi e intervalli di porte passive che non si sovrappongono.
- `xtask lab up | down | reset | status` e controlli di salute.
- Script di riferimento indipendente da LightFXP che esegue un FXP tra le due istanze glftpd con un client esistente o con comandi raw: serve a dimostrare che il laboratorio funziona prima di dare la colpa al nostro codice.

**Fatto quando:** `xtask lab up` porta tutti i servizi in stato sano da zero, e lo script di riferimento completa un FXP in chiaro e uno protetto da TLS tra le due istanze glftpd.

## Fase 2 — Protocollo puro e parser

- Parser delle risposte, costruttore dei comandi, `FEAT`, `227`/`229`, `PORT`/`EPRT`.
- Parser dei listati: Unix, `MLSD`, DOS/IIS, `STAT -l`, con rilevamento automatico. EPLF è escluso: lo usa un solo server ormai scomparso e FlashFXP non lo cita.
- XDUPE.
- Rilevamento del profilo server e tabella delle eccezioni.
- Raccolta di campioni reali catturati dal laboratorio come snapshot.
- Bersagli di fuzzing per ogni parser.

**Fatto quando:** gli snapshot coprono ogni server del laboratorio, i test a proprietà passano, e un'ora di fuzzing per bersaglio non produce panic.

## Fase 3 — Sessione FTP in chiaro e CLI

- Connessione, login, `SYST`/`FEAT`/`CLNT`/`OPTS UTF8`, cambio cartella.
- Listato con `LIST`, `STAT -l`, `MLSD`.
- Canale dati `PASV`, `EPSV`, `PORT`, `EPRT`.
- Download, upload, accodamento, ripresa con `REST`, ASCII/binario, `ABOR`.
- Creazione, rinomina, cancellazione, `SITE CHMOD`, comandi raw.
- Date dei file (`MDTM`, `MFMT`), `SIZE`.
- Timeout e anti-idle.
- Log del dialogo con password mascherate.
- CLI: `lightfxp ls | get | put | rm | mkdir | raw` con sito indicato per URL.

**Fatto quando:** la suite d'integrazione passa contro `libunftp` e contro ogni server FTP del laboratorio in chiaro, compresa la ripresa di un file interrotto a metà in entrambe le direzioni.

## Fase 4 — FTPS

- Astrazione `TlsBackend` e implementazione rustls.
- TLS esplicito (`AUTH TLS`, `AUTH SSL`) e implicito; `PBSZ`, `PROT P`/`PROT C`; opzioni "listato sicuro" e "trasferimento sicuro" indipendenti; `CCC`.
- Riuso della sessione TLS sul canale dati, con TLS 1.2 e con TLS 1.3.
- Verifica dei certificati: store di sistema e store proprio con conferma al primo uso e impronta.
- Certificati client, se FlashFXP li prevede (da confermare nell'inventario).

**Fatto quando:** listati e trasferimenti protetti passano contro ogni server del laboratorio, compresi quelli configurati per pretendere il riuso della sessione; un certificato che cambia blocca la connessione.

## Fase 5 — FXP e compatibilità glftpd

- Orchestratore FXP come descritto in 02: scelta del lato passivo, metodo alternativo, ripresa, `PRET`.
- FXP protetto con `SSCN` e con `CPSV`; ripieghi configurabili.
- Gestione degli errori dei due canali di controllo in parallelo, `ABOR` su entrambi.
- Specifiche glftpd: `STAT -l` come listato predefinito, XDUPE (modalità 2 e 3 come FlashFXP), chiusura delle sessioni fantasma con `!utente` (estensione), messaggi dello zipscript nel log, comandi `SITE` d'uso comune.
- CLI: `lightfxp fxp sorgente destinazione`.
- Esecuzione dell'intera matrice FXP di 05.

**Fatto quando:** la matrice FXP di 05 dà per ogni cella il risultato atteso; un FXP da circa 90 MB tra due glftpd protetto da TLS termina con dimensione e checksum corretti; un FXP interrotto riprende.

## Fase 6 — Impostazioni, siti, vault

- Modello tipizzato delle impostazioni a tre livelli (globale, gruppo, sito) con ereditarietà.
- `settings.toml`, `sites.toml`, `commands.toml`; versione dello schema e migrazioni.
- Vault con Argon2id e XChaCha20-Poly1305; sblocco dal keyring di sistema; cambio della master password.
- Modalità portabile.
- Mappa completa opzione FlashFXP → chiave LightFXP, generata dall'inventario 04, con test che segnala le opzioni non ancora mappate.

**Fatto quando:** ogni opzione dell'inventario 04 marcata "in ambito" ha una chiave, un valore predefinito e un test di lettura e scrittura; il vault supera i test con vettori noti e non lascia segreti nei log.

## Fase 7 — Motore: coda e regole

- Coda con tutti i tipi di elemento, espansione delle cartelle, riordino, pausa, ripetizione, salvataggio e caricamento, ripristino dopo un crash.
- Regole di trasferimento: lista ordinata con dimensione, data, tipo e azione, più i ripieghi e le opzioni avanzate (vedi 02 e 04 §4.9).
- Skiplist, lista di priorità, trasferimento selettivo, filtri.
- Tentativi e riconnessione, con contatori separati per upload, download e sito-a-sito; sessioni multiple per sito e trasferimenti simultanei come estensione.
- Limiti di banda.
- Azioni a fine coda.
- Bus degli eventi; CLI `lightfxp queue run file`.

**Fatto quando:** una coda mista (download, upload, FXP) con cartelle annidate e regole diverse termina correttamente nel laboratorio, sopravvive all'uccisione del processo a metà e riprende senza duplicare né perdere file.

## Fase 8 — Rete avanzata e TLS legacy

- Proxy SOCKS4, SOCKS4a, SOCKS5, HTTP CONNECT, varianti di proxy FTP; proxy anche per il canale dati.
- Server IDENT.
- Bouncer con più indirizzi.
- MODE Z.
- IPv6 completo.
- Modalità attiva dietro NAT: IP esterno, intervallo di porte.
- Backend OpenSSL per i siti legacy, con verifica preliminare di quale versione di OpenSSL supporta ancora TLS 1.0/1.1.

**Fatto quando:** ogni tipo di proxy funziona nel laboratorio per controllo e dati; il sito legacy del laboratorio si collega solo con il backend OpenSSL attivato e viene rifiutato con un errore chiaro dal backend predefinito.

## Fase 9 — SFTP e relay

- Sessione SFTP con tutti i metodi di autenticazione, store delle chiavi host, gestione delle chiavi.
- Implementazione di `RemoteFs` per SFTP con ripresa.
- Relay tra qualunque coppia di sessioni.
- Algoritmi SSH deboli attivabili per sito.

**Fatto quando:** la suite dei trasferimenti passa anche su SFTP; un relay SFTP → glftpd e uno glftpd → SFTP terminano con checksum corretto; una chiave host che cambia blocca la connessione.

## Fase 10 — GUI: base

- Guscio dell'applicazione: runtime in thread separato, canali comandi ed eventi.
- Pannelli file con tabelle virtualizzate, ordinamento, selezione, navigazione, menu contestuale, trascinamento tra pannelli.
- Site Manager di base e connessione rapida.
- Coda e log di stato.
- Dialoghi di conferma, di "file esistente", di certificato e di chiave host.
- Sei lingue, tema chiaro e scuro, scorciatoie di FlashFXP.
- Prototipo per scegliere tra `egui_tiles` ed `egui_dock`.

**Fatto quando:** dall'interfaccia si crea un sito, ci si collega a due glftpd del laboratorio, si mette in coda una cartella e la si trasferisce in FXP, vedendo log e avanzamento; una cartella con centomila voci scorre senza scatti; l'interfaccia resta reattiva durante i trasferimenti.

## Fase 11 — GUI: tutte le opzioni e gli strumenti

- Site Manager completo e impostazioni complete: ogni opzione dell'inventario 04 è raggiungibile dall'interfaccia, con ricerca.
- Comandi personalizzati con variabili, comandi raw, segnalibri.
- Strumenti: ricerca sul server, confronto e sincronizzazione di cartelle, navigazione sincronizzata, pianificatore, SFV e checksum, spazio occupato, modifica di file remoti, monitor degli appunti, statistiche per sito.
- Evidenziazione dei file, filtri, colonne configurabili.
- Test dell'interfaccia con `egui_kittest`.

**Fatto quando:** il test di copertura dichiara zero opzioni "in ambito" non esposte nell'interfaccia; le sei lingue non hanno chiavi mancanti.

## Fase 12 — Import da FlashFXP

Dettagli in 07.

- Procurare i file campione per ricavare i nomi delle chiavi non documentate.
- `Sites.dat` e `Quick.dat` (INI, password con XOR a chiave nota), `FlashFXP.ini`, code `.fqf`, `bookmarks.dat`, `Skiplist.dat`, `Favorite.dat`, `cmdv2.dat`, `Stats.dat`, export `.ftp` in XML.
- File protetti da "Application Password Protection": rilevati e rifiutati con istruzioni per disattivarla.
- Procedura guidata di import con anteprima e rapporto di ciò che non è stato convertito.

**Fatto quando:** un'installazione FlashFXP di prova con siti, password, code e comandi noti viene importata e il risultato coincide voce per voce con i valori attesi.

## Fase 13 — Rilascio 1.0

- Pacchetti per i tre sistemi con `cargo-dist`; firma su Windows, notarizzazione su macOS; AppImage, Flatpak, AUR.
- Aggiornamento automatico.
- Manuale utente e guida "da FlashFXP a LightFXP".
- Revisione di sicurezza del codice e delle dipendenze.
- Lista di controllo manuale eseguita sui tre sistemi.

**Fatto quando:** gli installer firmati si installano e si avviano su macchine pulite dei tre sistemi, e la lista di controllo è completa.
