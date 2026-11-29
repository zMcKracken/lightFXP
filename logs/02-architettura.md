# 02 — Architettura

## Principi

1. **Il motore non conosce l'interfaccia.** Tutto ciò che parla con i server vive in librerie senza GUI, guidabili da una CLI e dai test. La GUI invia comandi e riceve eventi.
2. **Tutto ciò che arriva dal server è input ostile.** Risposte, listati, indirizzi `PASV`, nomi di file: si analizzano con parser dedicati, testati a proprietà e con fuzzing, senza panic.
3. **Ogni opzione di FlashFXP è una chiave tipizzata.** Nessuna opzione vive solo in un widget. Le impostazioni hanno tre livelli: globale, gruppo di siti, sito. Il sito eredita dal gruppo, il gruppo dal globale, come le voci "Default" di FlashFXP.
4. **Le eccezioni per server sono dati, non `if` sparsi.** Un profilo server (glftpd, drftpd, ProFTPD, Pure-FTPd, vsftpd, ioFTPD, Serv-U, IIS, generico) raccoglie i comportamenti noti; il rilevamento automatico da banner, `FEAT` e `SYST` propone il profilo, l'utente può forzarlo.
5. **Sicuro per default, compatibile su richiesta.** Ogni indebolimento (TLS legacy, certificato non verificato, dati in chiaro durante un FXP, `PASV` verso un IP diverso da quello del server) è un'opzione esplicita del sito, visibile nell'interfaccia e nel log.

## Workspace

```
LightFXP/
├── Cargo.toml                 workspace, edition 2024, lints comuni, forbid(unsafe_code)
├── crates/
│   ├── lightfxp-proto/        protocollo FTP puro: nessuna rete, nessun async
│   ├── lightfxp-net/          connessione: DNS, proxy, TLS, ident, limiti di banda
│   ├── lightfxp-ftp/          sessione FTP/FTPS asincrona
│   ├── lightfxp-sftp/         sessione SFTP su russh
│   ├── lightfxp-vfs/          filesystem astratto: locale, FTP, SFTP
│   ├── lightfxp-engine/       coda, trasferimenti, FXP, relay, regole, pianificatore
│   ├── lightfxp-config/       impostazioni, siti, vault, migrazioni
│   ├── lightfxp-import/       import da FlashFXP
│   ├── lightfxp-cli/          binario `lightfxp` senza interfaccia
│   └── lightfxp-gui/          binario `lightfxp-gui` (eframe)
├── locales/                   en, it, es, ru, de, fr (.ftl)
├── lab/                       laboratorio Docker (vedi 05)
├── tests/                     test d'integrazione contro il laboratorio
├── fuzz/                      bersagli cargo-fuzz
├── xtask/                     comandi di sviluppo (lab up/down, certificati, rilascio)
└── logs/                      questo piano
```

Dipendenze tra crate, dal basso verso l'alto:

```
proto ─┐
net ───┼─► ftp ──┐
       └─► sftp ─┼─► vfs ─► engine ─► cli
config ──────────┘             │   └─► gui
import ─► config               └─► config
```

## `lightfxp-proto` — protocollo puro

Senza rete e senza async, quindi testabile con snapshot e fuzzing.

- **Risposte**: parser delle risposte a riga singola e multilinea (`226-` … `226 `), comprese le varianti non conformi (righe di continuazione senza codice, tipiche dei messaggi di glftpd e degli zipscript).
- **Comandi**: costruttore tipizzato per i comandi standard e passaggio diretto per i comandi raw.
- **`FEAT`**: analisi delle estensioni annunciate (`AUTH TLS`, `PBSZ`, `PROT`, `SSCN`, `CPSV`, `PRET`, `XDUPE`, `MLSD`/`MLST` con i fatti, `MFMT`, `MDTM`, `SIZE`, `REST STREAM`, `UTF8`, `CLNT`, `EPSV`/`EPRT`, `MODE Z`, `XCRC`/`XMD5`/`XSHA1`/`HASH`, `CCC`).
- **Indirizzi dati**: `227` (in tutte le forme sciatte che i server producono, comprese le risposte su più righe di DrFTPD), `229`, costruzione di `PORT`/`EPRT`.
- **Listati**: `ls -l` Unix (con le varianti di data, link simbolici, nomi con spazi), `MLSD`, DOS/IIS, `STAT -l` sul canale di controllo. Ogni formato ha il suo parser e un rilevatore automatico; il formato si può forzare per sito.
- **XDUPE**: analisi delle risposte `553- X-DUPE:` nelle varie modalità.
- **Profili server**: rilevamento da banner/`SYST`/`FEAT` e tabella delle eccezioni.

## `lightfxp-net` — connessione

- **Risoluzione e connessione**: IPv4 e IPv6, timeout, più indirizzi per sito (bouncer: elenco di host tentati in ordine o a rotazione).
- **Proxy**: SOCKS4, SOCKS4a, SOCKS5 (con autenticazione), HTTP CONNECT, proxy FTP nelle varianti di FlashFXP. Il proxy vale anche per le connessioni dati quando l'opzione lo richiede.
- **TLS**: trait `TlsBackend` con due implementazioni.
  - `rustls` (default): TLS 1.2 e 1.3, provider `aws-lc-rs`.
  - `openssl` (feature `legacy-tls`): solo per i siti marcati legacy.
  - Verifica dei certificati: store di sistema, più uno store proprio "fidati al primo uso" con impronta SHA-256 per i certificati self-signed. Se l'impronta di un sito noto cambia, la connessione si ferma e chiede.
  - **Riuso della sessione TLS sul canale dati**: la connessione dati deve riprendere la sessione del canale di controllo, perché molti server lo pretendono (`require_ssl_reuse` di vsftpd, ProFTPD). Il backend espone la cache di sessione per connessione di controllo. Con TLS 1.3 i ticket sono monouso e il comportamento varia da server a server: è uno dei rischi principali e ha test dedicati nel laboratorio.
- **Modalità attiva**: ascolto su interfaccia e intervallo di porte configurabili, IP esterno dichiarato a mano o ricavato dal canale di controllo.
- **Server IDENT** (porta 113) opzionale, con utente e sistema configurabili: alcuni server della scena lo richiedono.
- **Limiti di banda**: token bucket globale, per sito e per trasferimento, separati per download e upload.

## `lightfxp-ftp` — sessione FTP/FTPS

Una sessione possiede un canale di controllo e crea canali dati su richiesta. Ogni riga inviata e ricevuta è pubblicata come evento (è la "finestra di stato" di FlashFXP), con le password mascherate.

Sequenza di accesso, ogni passo regolato da un'opzione del sito:

1. Connessione (diretta o via proxy), TLS immediato se implicito.
2. Banner `220`; rilevamento del profilo server.
3. `AUTH TLS` (o `AUTH SSL`) se esplicito; fallimento o prosecuzione in chiaro secondo l'opzione.
4. `USER` / `PASS` / `ACCT` (quest'ultimo alla richiesta `332`); password monouso S/KEY riconosciuta automaticamente; su glftpd, se l'estensione è attiva, riconnessione con `!utente` per chiudere le sessioni fantasma quando il server risponde che le connessioni sono troppe.
5. `PBSZ 0`, `PROT P` o `PROT C` secondo le opzioni "listato sicuro" e "trasferimento sicuro".
6. `SYST`, `FEAT`, `CLNT`, `OPTS UTF8 ON`, `TYPE`, `MODE Z` se richiesto.
7. Comandi personalizzati dopo il login; cambio alla cartella iniziale.

Funzioni:

- **Listato**: `LIST -al`, `STAT -l` (nessuna connessione dati: è il modo veloce su glftpd), `MLSD`, con scelta automatica o forzata; cache dei listati; `PRET` prima del comando dati quando il server lo richiede (drftpd).
- **Trasferimento**: `RETR`/`STOR`/`APPE`, ripresa con `REST`, ASCII/binario/automatico per estensione, conservazione delle date (`MDTM`, `MFMT`), verifica (`SIZE`, `XCRC` e simili), `ABOR` robusto, timeout distinti per connessione, dati e inattività.
- **Mantenimento**: anti-idle con comando configurabile (`NOOP`, `PWD`, `STAT`, `LIST`, casuale), anche durante i trasferimenti lunghi.
- **Comandi**: raw, `SITE` (CHMOD e gli altri), comandi personalizzati con variabili.
- **Primitive FXP**: `PASV`/`CPSV`/`PORT`, `SSCN ON|OFF`, `PRET`, usate dall'orchestratore nel motore.

## `lightfxp-sftp` — sessione SFTP

Su `russh` e `russh-sftp`. Autenticazione con password, chiave pubblica (file, agent SSH, Pageant), keyboard-interactive. Chiavi host in uno store proprio con conferma al primo uso e blocco se cambiano. Algoritmi moderni di default; quelli deboli (`ssh-rsa` con SHA-1, gruppi DH piccoli) attivabili solo per sito, con la stessa logica del TLS legacy. Niente FXP: i trasferimenti sito-a-sito passano dal relay.

## `lightfxp-vfs` — filesystem astratto

Un trait `RemoteFs` comune a locale, FTP e SFTP: elenca, informazioni su un file, apri in lettura da un offset, apri in scrittura (nuovo, accoda, riprendi), crea cartella, rinomina, cancella, cambia permessi, cambia data. Ogni implementazione dichiara le proprie capacità (ripresa, FXP, checksum lato server, permessi Unix, comandi raw), così il motore e la GUI abilitano solo ciò che il server sa fare.

## `lightfxp-engine` — motore

- **Coda**: elementi download, upload, FXP, relay, cancellazione, comando raw; cartelle espanse durante l'esecuzione; riordino, pausa, ripetizione; salvataggio e caricamento; persistenza automatica per riprendere dopo un crash; azioni a fine coda (disconnetti, esci, spegni, esegui un programma).
- **Regole di trasferimento ("file esistente")**: lista ordinata di regole come in FlashFXP 4.x/5.x, dove vince la prima che corrisponde. Ogni regola confronta dimensione (più piccolo, uguale, più grande, diverso) e data (più vecchio, uguale, più recente, diverso) della destinazione rispetto alla sorgente, per tipo di trasferimento (download, upload, sito-a-sito), e sceglie un'azione: chiedi, sovrascrivi, salta, riprendi, rinomina il file esistente. In più: azione se nessuna regola corrisponde, azione in caso di errore, attesa con sovrascrittura automatica, KB di rollback alla ripresa, ripresa solo in binario, richiesta di dimensione e data prima del trasferimento, conservazione della data. Valgono a livello globale, per sito e per attività pianificata.
- **Skiplist, lista di priorità, trasferimento selettivo, filtri**: per sito e globali.
- **Tentativi**: numero e intervallo, riconnessione automatica, cambio di IP del bouncer.
- **Sessioni multiple** (estensione, spenta di default): più connessioni per sito entro il limite configurato, per trasferimenti simultanei. FlashFXP trasferisce un file alla volta per istanza.
- **Strumenti**: ricerca di file sul server, confronto e sincronizzazione di cartelle, navigazione sincronizzata, calcolo dello spazio occupato, controllo SFV e checksum, pianificatore, modifica di un file remoto con un editor esterno e ricaricamento al salvataggio.
- **Bus degli eventi**: avanzamento, righe di log, cambi di stato, richieste di conferma. La GUI e la CLI sono due consumatori dello stesso bus.

### Orchestratore FXP

Il cuore del progetto. Per ogni trasferimento sito-a-sito:

1. **Preparazione** su entrambe le sessioni: `TYPE I`; `MODE` coerente; `REST` sui due lati se si riprende (offset = dimensione sulla destinazione); `PRET RETR`/`PRET STOR` se richiesto.
2. **Scelta del lato passivo**: come in FlashFXP, di default la sorgente (`RETR`) riceve `PASV` e l'indirizzo della sua risposta `227` va alla destinazione (`STOR`) come `PORT`. Due opzioni per sito invertono i ruoli: "Transfer From (RETR) Active Mode (PORT)" sulla sorgente e "Transfer To (STOR) Passive Mode (PASV)" sulla destinazione. L'opzione a tre stati "Use site IP for passive mode connections" decide se l'IP della `227` viene sostituito con l'indirizzo a cui il client è collegato.
3. **Protezione del canale dati** (FXP sicuro). Con `PROT P` su entrambi, uno solo dei due server deve passare al ruolo di client TLS, altrimenti la connessione dati fallisce. Le prove nel laboratorio (05) hanno mostrato che l'orientamento conta: se a fare da client TLS è il server che invia, alcuni destinatari ricevono il file troncato mentre il mittente dichiara successo. Quindi, in ordine di preferenza:
   - `SSCN ON` al server che **riceve**, se lo supporta;
   - `CPSV` al posto di `PASV` sul server che riceve, se è il lato passivo e lo supporta (estensione: FlashFXP documenta solo `SSCN`);
   - solo se il destinatario non ha né l'uno né l'altro, `SSCN ON` o `CPSV` sul mittente, con verifica della dimensione obbligatoria;
   - se nessuno dei due server ha `SSCN` o `CPSV`: secondo l'opzione, dati in chiaro (`PROT C`) con avviso, oppure relay, oppure errore.

   Lo stato di `SSCN` è tenuto dal client, perché la risposta del server non lo riflette in modo affidabile, e viene riportato a `OFF` quando la sessione torna a trasferimenti normali. Su DrFTPD `SSCN ON` va inviato dopo `PROT P`. `PRET` si invia solo ai server che lo annunciano o per cui è forzato.
4. **Avvio**: `STOR` sulla destinazione, `RETR` sulla sorgente; attesa di `150` su entrambi, poi di `226` su entrambi. I due canali di controllo si leggono in parallelo.
5. **Durante**: nessun dato passa dal client, quindi l'avanzamento è solo tempo trascorso, più un sondaggio opzionale della dimensione sulla destinazione attraverso una seconda sessione. Anti-idle attivo.
6. **Fallimenti e ripieghi**: se un lato rifiuta (`500`/`501`/`425`/`426`, "FXP not allowed", indirizzo estraneo rifiutato) si scambia il lato passivo e si riprova una volta; poi si passa al ripiego configurato. `ABOR` su entrambi in caso di annullamento o timeout.
7. **Dopo**: il trasferimento è riuscito solo se il **destinatario** ha risposto `226` e `SIZE` sul destinatario dà la dimensione attesa; il `226` del mittente da solo non basta. Un file corto viene ritrasferito. Messaggi dello zipscript di glftpd riportati nel log; risposte XDUPE usate per togliere dalla coda i file già presenti.
8. **Attese**: il timeout della risposta finale supera quello del server (glftpd segnala un FXP fallito dopo 15 secondi). Le risposte `435`, i rifiuti di glftpd per indirizzi privati e gli altri errori riconoscibili vengono tradotti in un messaggio che dice all'utente cosa fare.

La matrice delle combinazioni server × server × protezione da provare è nel documento 05.

### Relay

Per le coppie senza FXP, e per i siti impostati sul metodo "Indirect (protocol independent)": lettura in streaming dalla sorgente e scrittura sulla destinazione attraverso `RemoteFs`, senza passare dal disco, con ripresa quando entrambi i lati la supportano. Mostra avanzamento e velocità reali, a differenza dell'FXP.

## `lightfxp-config` — impostazioni e segreti

- **File**: `settings.toml` (globali), `sites.toml` (gruppi e siti, senza segreti), `vault.bin` (password, passphrase, chiavi private), database embedded (coda, statistiche per sito, cache, chiavi host, certificati accettati), `commands.toml` (comandi personalizzati).
- **Percorsi**: cartelle standard del sistema operativo; modalità portabile se accanto all'eseguibile c'è un file marcatore, come in FlashFXP.
- **Vault**: chiave derivata dalla master password con Argon2id, contenuto cifrato con XChaCha20-Poly1305, intestazione con versione e parametri. Il keyring di sistema può conservare la chiave per lo sblocco automatico. I segreti in memoria sono azzerati al rilascio e non compaiono mai nei log.
- **Versione dello schema** e migrazioni in avanti a ogni cambio di formato.
- **Mappa delle opzioni**: ogni opzione dell'inventario FlashFXP (04) corrisponde a una chiave documentata; serve sia all'import sia a verificare la copertura.

## `lightfxp-gui` — interfaccia

Il runtime tokio con il motore gira in un thread a parte. La GUI invia comandi su un canale e riceve eventi; a ogni evento chiede un ridisegno. Nessuna operazione di rete o di disco blocca il thread dell'interfaccia.

Interfaccia ripensata, stesse funzioni:

- pannelli file affiancabili (locale/sito oppure sito/sito), ciascuno con schede per più sessioni;
- coda e log di stato come pannelli agganciabili;
- Site Manager con ricerca, gruppi ed ereditarietà visibile (ogni opzione mostra se il valore è proprio del sito o ereditato);
- impostazioni con ricerca testuale su tutte le opzioni;
- tabelle virtualizzate: una cartella con centomila voci deve scorrere senza scatti;
- scorciatoie da tastiera di FlashFXP disponibili come schema predefinito;
- tema chiaro e scuro, colori di evidenziazione dei file configurabili;
- accessibilità tramite AccessKit, che è anche il canale dei test automatici dell'interfaccia.

## Test

| Livello | Cosa | Con cosa |
|---------|------|----------|
| Unità | Parser, regole, vault, mappa delle opzioni | `insta`, `proptest` |
| Fuzzing | Risposte, listati, `227`/`229`, `FEAT`, XDUPE, file importati | `cargo-fuzz` |
| Integrazione rapida | Login, listato, trasferimenti, ripresa, TLS | `libunftp` dentro il processo di test |
| Integrazione reale | Tutti i server del laboratorio, matrice FXP, proxy, ident, SFTP | Docker Compose (05), solo su Linux |
| Interfaccia | Flussi principali e snapshot dei dialoghi | `egui_kittest` |
| Manuale | Trascinamento, font, firma degli installer sui tre OS | Lista di controllo per rilascio |

Non c'è una pipeline ospitata (decisione D12). Il controllo è locale: `cargo xtask check` esegue formattazione, clippy senza avvisi, tutti i test, coerenza delle traduzioni e `cargo-deny`, e va eseguito prima di ogni commit. I test contro il laboratorio Docker si lanciano a parte perché richiedono i container. La verifica su Windows e macOS non ha ancora una sede (vedi 08).

## Rilascio

Build con `cargo-dist` per Windows (x64, ARM64), macOS (Apple Silicon, Intel), Linux (x64, ARM64). Pacchetti: MSI, DMG, AppImage, Flatpak, AUR. Firma del codice su Windows e notarizzazione su macOS (servono certificati a pagamento o un programma per progetti open source: vedi 08). Aggiornamento automatico con `axoupdater`, disattivabile.
