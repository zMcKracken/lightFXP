# 09 — Piano di test

Regola decisa dall'utente (D16): **nei test si provano tutte le opzioni di FlashFXP e le loro combinazioni.** Questo documento dice come, e come si verifica che nessuna opzione resti fuori.

## Principi

1. **Ogni opzione dell'inventario (04) ha almeno un test che la esercita.** Non basta che l'opzione esista nella configurazione: un test deve cambiare il suo valore e osservare che il comportamento cambia come atteso.
2. **Le opzioni che interagiscono si provano in combinazione**, non una per volta. Due opzioni interagiscono quando l'effetto dell'una dipende dall'altra: per esempio modalità dati, cifratura e metodo di listato.
3. **Si prova contro server veri** ogni volta che il comportamento dipende dal server. Il laboratorio (05) esiste per questo.
4. **Un test fallito blocca il commit.** `cargo xtask check` li esegue tutti, tranne quelli che richiedono i container, che hanno un comando dedicato.
5. **La copertura si misura, non si dichiara.** Un registro elenca ogni opzione con i test che la coprono; un controllo fallisce se un'opzione "in ambito" non ne ha.

## Come si evita l'esplosione delle combinazioni

FlashFXP ha qualche centinaio di opzioni: provarle tutte contro tutte è impossibile e inutile, perché la maggior parte non si influenza. Si usano tre livelli.

| Livello | Quando | Come |
|---------|--------|------|
| **Esaustivo** | Logica pura con poche variabili, dove ogni caso è economico | Si enumerano tutte le combinazioni in un ciclo. Esempio: le regole di trasferimento hanno 5 confronti di dimensione × 5 di data × 4 tipi × 5 azioni: 500 casi, tutti provati |
| **A matrice** | Opzioni che interagiscono e dipendono dal server | Prodotto completo delle dimensioni, eseguito contro il laboratorio. Esempio: la matrice FXP |
| **A coppie** | Molte opzioni che potrebbero interagire | Si genera un insieme di casi in cui ogni coppia di valori compare almeno una volta. Copre i difetti dovuti all'interazione di due opzioni con poche decine di casi invece di migliaia |

Le opzioni puramente visive (colori, font, disposizione) si provano una per volta con le immagini di confronto dell'interfaccia.

## Matrici

### Connessione e trasferimento

Ogni cella è: login, listato, upload, download, ripresa, verifica byte per byte.

| Dimensione | Valori |
|------------|--------|
| Server | glftpd originale, glftpd con spegnimento TLS pulito, ProFTPD, Pure-FTPd, vsftpd, DrFTPD, legacy |
| Tipo di connessione | FTP, TLS esplicito con `AUTH TLS`, TLS esplicito con `AUTH SSL`, TLS implicito |
| Versione TLS | 1.3, 1.2, e 1.0/1.1 sul server legacy con il backend OpenSSL |
| Modalità dati | Passiva (`PASV`), passiva estesa (`EPSV`), attiva (`PORT`), attiva estesa (`EPRT`) |
| Comando di listato | Automatico, `LIST`, `MLSD`, `STAT -l` |
| Listato cifrato | Sì, no |
| Trasferimento cifrato | Sì, no |
| Ripresa upload | `REST` + `STOR`, `APPE` |
| Tipo di trasferimento | Binario, ASCII, automatico |
| MODE Z | Spento, acceso |

Le combinazioni impossibili (per esempio `MLSD` su glftpd, che non lo ha) non si saltano: si prova che LightFXP le rifiuti o ripieghi come deve.

### FXP

Prodotto completo, come la matrice osservata in 05.

| Dimensione | Valori |
|------------|--------|
| Sorgente × destinazione | Tutte le coppie ordinate di server |
| Protezione | In chiaro; controllo cifrato e dati in chiaro; `SSCN` sul mittente; `SSCN` sul destinatario; `CPSV` sul mittente; `CPSV` sul destinatario; `PROT P` senza nulla (deve fallire in modo pulito) |
| Lato passivo | Sorgente, destinazione, e le due caselle di inversione per sito |
| Metodo | Diretto, indiretto |
| Ripresa | Da zero, da metà |
| Esito atteso | Quello osservato in 05, cella per cella, compresi i casi di troncamento che LightFXP deve evitare o rilevare |

### Proxy

Ogni tipo (i sedici dell'inventario, 04 §8) × controllo e dati × con e senza autenticazione.

### Regole di trasferimento, skiplist, filtri

Esaustive, come logica pura: ogni confronto × ogni tipo di trasferimento × ogni azione, più i ripieghi ("se nessuna regola corrisponde", "in caso di errore"), il rollback alla ripresa e la conservazione della data. Skiplist: ogni tipo di confronto (nome di file, nome di cartella, percorso di file, percorso di cartella, qualsiasi) × ogni sintassi di maschera (caratteri jolly, insiemi, espressioni regolari).

### Coda

Ogni tipo di elemento × ogni stato × ogni operazione (sposta, ripeti, segna come fallito, espandi), più l'interruzione a metà e il ripristino.

## Il registro di copertura

Un file elenca ogni opzione dell'inventario con un identificativo, lo stato e i test che la coprono:

```toml
[[option]]
id = "site.ftp.list-command"
label = "List command"            # etichetta di FlashFXP
inventory = "04 §2.2"
status = "covered"                # covered | planned | out-of-scope
tests = ["lab::listing_methods", "unftp::both_data_listing_methods_agree"]
```

`cargo xtask check` controlla che:

- ogni opzione `covered` citi almeno un test che esiste davvero;
- nessuna opzione in ambito resti `planned` oltre la fase in cui viene implementata;
- ogni opzione `out-of-scope` abbia una motivazione scritta (per esempio il plugin per Internet Explorer, o lo spegnimento del modem).

Il registro nasce con la fase 6, quando ogni opzione diventa una chiave di configurazione; fino ad allora la copertura si tiene per fase, nei criteri "fatto quando" della roadmap.

## Dove girano i test

| Insieme | Comando | Richiede |
|---------|---------|----------|
| Unità, proprietà, server FTP interno | `cargo xtask check` | Nulla |
| Laboratorio | `cargo xtask lab test` (avvia i container necessari, esegue, spegne) | Docker |
| Immagini dell'interfaccia | `cargo test -p lightfxp-gui --test screenshots -- --ignored` | Una scheda grafica |

Nessun test gira su GitLab (D12). I container si accendono solo per il tempo dei test (D13). I file di prova non superano i 90 MB circa (D11).

## Stato

| Area | Coperto oggi |
|------|--------------|
| Parser del protocollo | 112 test unitari, 11 a proprietà (2000 casi ciascuno), 10 con risposte reali catturate dai cinque server |
| Sessione FTP | 17 test unitari; 8 contro un server FTP reale interno ai test: login, negoziazione, listato con `LIST` e `MLSD`, upload, download, ripresa del download, cartelle, rinomina, cancellazione, rifiuti, comandi diretti, tentativo di iniezione di comandi |
| Opzioni della connessione dati | 8 test contro il server interno: modalità attiva, attiva entro un intervallo di porte, intervallo senza porte libere (errore prima di inviare qualsiasi comando), passiva come predefinita, passiva estesa, ripresa dell'upload con `REST`+`STOR` e con `APPE`, tipo ASCII, `TYPE` non ripetuto |
| Sessione FTP contro il laboratorio | 12 test (`cargo xtask lab test`) contro glftpd, ProFTPD, Pure-FTPd, vsftpd e DrFTPD veri, in chiaro: riconoscimento del server, scelta automatica del listato, i tre metodi di listato forzati (compreso il rifiuto di `MLSD` dove manca), upload, `SIZE`, download, ripresa, `MDTM`, rifiuti, `PRET` e dati su host diverso con DrFTPD, XDUPE e rifiuto dei duplicati su glftpd |
| Laboratorio | Prove di riferimento con un client indipendente: 26 endpoint e 198 celle FXP |
| Interfaccia | Traduzioni coerenti nelle sei lingue (183 messaggi), controllo di accessibilità, cinque immagini con dati finti |
| Servizio del motore | 3 test contro il server interno: due pannelli, navigazione, upload e download con avanzamento, log senza password, errori che lasciano il motore utilizzabile |
| Interfaccia collegata al motore | 3 test contro il server interno, senza aprire finestre: connessione rapida, doppio clic su cartella e su file, trasferimento della selezione, indirizzo non valido, connessione rifiutata. Più una prova dal vivo con due glftpd (certificato approvato per impronta, cinque upload, cinque trasferimenti da sito a sito cifrati) che produce l'immagine di riferimento |
| TLS contro il laboratorio | 20 test: per ciascuno dei cinque server TLS esplicito 1.3, esplicito 1.2 e implicito dove esiste, con upload, listato e download cifrati; `AUTH SSL`; controllo cifrato con dati in chiaro; listati cifrati con trasferimenti in chiaro; certificato sconosciuto rifiutato, poi accettato per impronta, impronta sbagliata rifiutata; le radici di sistema non bastano per una CA privata |
| FXP contro il laboratorio | 8 test: la matrice completa tra glftpd originale, glftpd con spegnimento pulito, ProFTPD, Pure-FTPd e vsftpd, ogni coppia ordinata con entrambi i lati passivi, in chiaro (40 celle, tutte riuscite, verificate rileggendo i byte) e cifrata (40 celle: 32 riuscite, di cui 24 con il destinatario come client TLS e 8 con il mittente; 4 impossibili per mancanza di `SSCN`/`CPSV` su entrambi i server; 4 troncamenti noti rilevati come errore); DrFTPD con glftpd nei due versi; ripiego in chiaro quando consentito; rifiuto se un controllo non è cifrato; file sorgente mancante con sessioni ancora utilizzabili; ripresa da un offset; 90 MB tra due glftpd cifrato, riletto e confrontato byte per byte (il trasferimento tra i due container dura circa un quarto di secondo) |
| Scelta del metodo di cifratura FXP | Esaustiva: tutte le 32 combinazioni di capacità dei due server e lato passivo |
| Impostazioni | 93 test: valori predefiniti che seguono FlashFXP, lettura e scrittura di ogni sezione, file parziali o con chiavi sconosciute, ereditarietà a tre livelli, scelte scritte in kebab-case |
| Copertura delle opzioni | 6 test che leggono l'inventario 04: 225 righe di opzioni, ognuna con una chiave o con un motivo dichiarato per non averla (7 casi: funzioni legate a Windows, pulsanti, la password che sta nel vault); ogni chiave esistente dichiara l'opzione da cui viene, oppure è nell'elenco delle 6 estensioni di LightFXP con la sua ragione |
| Regole di trasferimento | Esaustivo: 5 confronti di dimensione × 5 di data × 4 tipi × 5 azioni; rilevamento delle regole irraggiungibili verificato contro la definizione su tutte le coppie; skiplist nei cinque modi di confronto; maschere con classi, escape ed espressioni regolari |
| Vault | 14 test: vettore indipendente (chiave da `openssl kdf ARGON2ID`, cifratura da un'implementazione Python verificata sui vettori della bozza XChaCha), riproduzione byte per byte con lo stesso nonce, password sbagliata, ogni byte alterato (intestazione compresa) rilevato, nonce nuovo a ogni scrittura, nomi e segreti assenti dal file e dall'output di debug, parametri ostili rifiutati prima di qualsiasi lavoro, cambio della master password |
| Rubrica dei siti | 24 test: indirizzi in tutte le forme documentate, elenco di bouncer con punto di partenza, i cinque tipi di connessione e di accesso, copia come URL e ritorno, albero dei gruppi, rinomina e spostamento, eliminazione di un gruppo con tutto il contenuto, ereditarietà attraverso i gruppi, ricerca, file riparato dopo una modifica a mano, cronologia della connessione rapida |
| Archiviazione | 11 test: cartella nuova, salvataggio atomico con copia della versione precedente, file incomprensibile o di una versione più recente segnalato e lasciato intatto, vault leggibile solo dal proprietario, scelta della cartella (riga di comando, variabile, portabile, utente) |
| Da sito salvato a sessione | 22 test: ogni opzione mappata sull'opzione di sessione corrispondente, una per una; l'indirizzo forzato in modalità attiva in tutte le 16 combinazioni; intervallo di porte; opzioni che richiedono il backend legacy rifiutate invece che ignorate; certificati approvati; password mai stampata |
| Connessione da sito salvato | 5 test contro il server interno: primo indirizzo morto e secondo vivo, ordine del dialogo (login, comandi di login, cartella remota), numero di tentativi e pausa rispettati, tentativi interrotti da una disconnessione senza perdere le altre richieste. Più 3 test sui socket: buffer di invio e ricezione, ascolto in modalità attiva, indirizzo locale di partenza |
| Site Manager e vault nell'interfaccia | 11 test, 5 dei quali contro il server interno: sito creato, salvato, collegato e ritrovato al riavvio con la password solo dopo lo sblocco; master password sbagliata; rinuncia alla master password e password digitata; accesso con richiesta della password una volta per esecuzione; accesso anonimo; nome utente mancante; cronologia della connessione rapida; controlli su nome, indirizzi e porta; modifiche non salvate; duplicazione ed eliminazione con i segreti; gruppi; tutte le sezioni disegnate nelle sei lingue |
| Comandi personalizzati | 15 test: ogni token (`%f %n %e %o %g %p %c %d[..] %[n] %b[..] %%`), un comando per ogni elemento selezionato, gruppi che tengono insieme `RNFR`/`RNTO`, domande in ordine e risposte riutilizzate, le quattro funzioni anche annidate e con alfabeti non latini, ciò che non è un token inviato com'è, comandi con script (`Delay`, `List`, `Compare`, `&window`, `&list`, `&cd`, `&switch`), scorciatoie nelle sei combinazioni ammesse. I nomi che arrivano dal server non possono riscrivere il comando né introdurre un'interruzione di riga |
| Portachiavi di sistema | 4 test con un custode in memoria (sblocco automatico solo se richiesto, copia aggiornata al cambio della master password, copia non più valida rimossa, sistema senza portachiavi segnalato senza conseguenze), 2 nell'interfaccia, più una prova manuale contro il portachiavi vero della sessione: `cargo test -p lightfxp-config --features system-keyring -- --ignored system_store` |
| Modello della coda | 17 test: aggiunta in cima, in fondo e dopo un elemento; le quattro mosse su una selezione, compresi i bordi; rimozione che non tocca l'elemento in lavorazione; reset, pulizia e marcatura dei falliti; cancellazione che aspetta i trasferimenti di ciò che cancella, concede un secondo tentativo ai falliti e poi rinuncia; cartella sostituita dal suo contenuto in ordine di priorità; file della coda che contiene solo ciò che resta da fare |
| Decisioni su un file | 16 test, esaustivi dove le combinazioni sono poche: confronto delle date alla precisione della meno precisa; ogni azione delle regole; ripresa in tutte le combinazioni di dimensioni, supporto del sito, solo-binario e rollback; azione dopo un errore; tentativi per tipo; conversione del nome; ASCII per estensione o nome; skiplist nelle 24 combinazioni dei suoi interruttori; file vuoti, nascosti, trasferimento selettivo; maschere di cancellazione |
| Limiti di banda | 8 test con l'orologio simulato: durata di scritture e letture a cinque velocità, flusso regolare invece di raffiche, due flussi sotto lo stesso limite, cambio di velocità durante il trasferimento, nessun accumulo durante l'inattività; reti locali riconosciute |
| Coda contro il server interno | 28 test: cartella annidata caricata e riscaricata identica con l'ordine di priorità verificato; ogni azione su un file esistente con il contenuto controllato byte per byte; domanda con ognuna delle quattro risposte e con l'attesa; ripresa dell'upload con `REST` e con `APPE`; rollback; skiplist, file vuoti, cartelle vuote, trasferimento selettivo; conversione del nome e `TYPE A`/`TYPE I`; data conservata; rifiuto definitivo; tentativi ripetuti, in fondo alla coda, rimozione dei falliti, secondo giro a fine coda; limite di banda applicato, tolto e ignorato in rete locale; arresto dopo l'elemento corrente; interruzione e ripresa; modifica della coda in corsa; cancellazioni, rinomine, comandi; spostamento (trasferimento + cancellazione); sincronizzazione con cancellazione; caricamento di un file di coda; keep-alive; disconnessione a fine coda |
| Sopravvivenza della coda | 1 test che uccide il motore a metà del terzo file su cinque: il file salvato contiene i tre rimasti, un nuovo motore lo carica, riprende il terzo dal punto in cui era (`REST`), non riscarica i primi due e alla fine i cinque file sono identici agli originali |
| Coda nell'interfaccia | 3 test contro il server interno: domanda sul file esistente e risposta; accodamento senza avvio, pulizia, avvio con nulla selezionato; coda ritrovata al riavvio dell'applicazione |
| `lightfxp queue run` | 4 test che eseguono il programma vero: coda mista portata a termine con resoconto, codice d'uscita di errore se un elemento fallisce, file esistenti secondo `--when-asked`, errori spiegati (file mancante o non valido, sito non indicato, più di due siti) |
| Coda contro il laboratorio | 10 test (`cargo xtask lab test`): una release con sottocartella va da questo computer a un server, da lì a un secondo server da sito a sito cifrato, e torna indietro identica, su quattro percorsi (glftpd → glftpd, ProFTPD → glftpd, Pure-FTPd → ProFTPD, vsftpd → glftpd); un download da 12 MB interrotto a metà e ripreso su glftpd, ProFTPD, Pure-FTPd e vsftpd, con la stessa connessione riutilizzata dopo l'interruzione; data conservata con `MFMT` su ProFTPD; glftpd che rifiuta un duplicato e nomina gli altri file che ha già, tolti dalla coda senza tentarli; glftpd che rifiuta gli upload in ASCII e la "smart mode" che ripiega sul binario una volta sola per connessione |
| Fine riga nei trasferimenti di testo | 5 test: conversione in uscita e in entrata indipendente da come il flusso viene spezzato (ogni punto di taglio, e byte per byte), andata e ritorno senza modifiche; più un test contro il server interno che verifica i byte sul filo |
| Protocolli dei proxy | 15 test che confrontano i byte inviati con quelli prescritti dalle RFC (SOCKS 4, 4a, 5 con e senza password, indirizzi IPv4, IPv6 e nomi, `BIND`, HTTP CONNECT con l'esempio della RFC 7617), ogni codice di rifiuto, proxy che riaggancia senza rispondere, impossibilità di iniettare intestazioni o campi |
| Proxy FTP | 5 test puri: la sequenza di comandi di ognuno degli undici tipi di FlashFXP, password mascherate nel log, numerazione; più 2 contro un proxy FTP di prova: gli undici tipi eseguiti per intero, password non richiesta, `ACCT`, rifiuti |
| Sessione attraverso i proxy | 4 test con proxy di prova interni: controllo e dati attraverso ogni tipo, nome risolto dal proxy, password, modalità attiva con `BIND` su SOCKS 4 e 5 e rifiuto chiaro su HTTP, proxy che non raggiunge il server |
| Proxy contro il laboratorio | 9 test di sessione con proxy veri: SOCKS 4, 4a e 5 di OpenSSH (per nome e per indirizzo), SOCKS 5 con password di microsocks, HTTP CONNECT di tinyproxy con e senza autenticazione, TLS dentro ogni tunnel, credenziali sbagliate, server irraggiungibile, proxy FTP di proxy-suite con `USER utente@host:porta`. Più 1 test del motore: una release caricata e riscaricata identica attraverso ognuno dei sette proxy. La modalità attiva attraverso SOCKS è provata solo con il proxy di prova: nessun proxy del laboratorio offre `BIND` |
| Riuso della sessione TLS | 2 test di laboratorio: ProFTPD e vsftpd nelle impostazioni di fabbrica (porta 2121), che rifiutano una connessione dati senza riuso, accettano nove trasferimenti consecutivi con TLS 1.3 e con TLS 1.2; sui server che non lo pretendono è registrato che cosa accade (glftpd riprende dopo i primi trasferimenti, Pure-FTPd mai) |
| Profili di proxy | 4 test: i sedici tipi numerati di FlashFXP tradotti nel proxy giusto, scelta per sito (globale, nessuno, per nome), profilo inesistente o tipo sconosciuto rifiutati invece di collegarsi direttamente, password richiesta |
| MODE Z | 10 test di laboratorio contro ProFTPD, l'unico che comprime: giro completo compresso in chiaro e sotto TLS con ripresa a un offset, solo alcuni tipi di trasferimento compressi (il modo va e viene), server senza compressione mai interpellati, regola della rete locale, limite di ProFTPD sugli upload che si espandono enormemente (registrato) e ripiego del motore senza compressione, sito-a-sito compresso tra due ProFTPD e non usato quando un solo server può, comandi diretti che cambiano modo notati dalla sessione. Più 1 test su tutte le 16 combinazioni delle opzioni |
| IDENT | 7 test: risposta nel formato della RFC 1413, richieste non valide, impossibilità di far dire altro alla risposta, più richieste insieme, flusso di byte senza fine riga, arresto. Più 2 del motore: servizio sempre attivo, spento, attivo solo durante la connessione e con l'utente del sito; porta non utilizzabile segnalata senza conseguenze. Non provato contro un server vero: il firewall di questa macchina blocca le connessioni dai container |
| IPv6 | 1 test contro il server interno su `::1`: `EPSV` usato al posto di `PASV`, `EPRT` inviato nel formato giusto (il server di prova non lo implementa: rifiuto pulito). Il laboratorio non ha una rete IPv6 |
| TLS legacy | 4 test puri e 5 di laboratorio contro il server volutamente vecchio: TLS 1.1 esplicito senza `FEAT`, TLS 1.0 implicito, TLS 1.2 con soli cifrari RSA-CBC, ognuno con upload, listato, download e una lunga serie di connessioni dati che riprendono tutte la sessione; certificato sconosciuto rifiutato con impronta, approvato per impronta, impronta sbagliata, nome sbagliato; versione minima rispettata; lista di cifrari personalizzata; il backend predefinito rifiuta i tre server con l'allarme TLS riportato. Più 1 test del motore: sito non marcato rifiutato, sito marcato raggiunto sulle tre porte con una release caricata e riscaricata identica |
| Sessione SFTP | 7 test puri (chiave host sconosciuta, accettata, cambiata; solo gli algoritmi che la libreria possiede e nell'ordine scelto; `none` mai offerto qualunque cosa dica la lista; voci del listato; segreti mai stampati; errori passeggeri e definitivi) e 19 di laboratorio contro due OpenSSH: chiave sconosciuta rifiutata con l'impronta che stampa `ssh-keygen`, chiave cambiata che blocca anche con la password giusta, password sbagliata, chiave privata con e senza passphrase, chiave rifiutata con ripiego sulla password, agente con zero chiavi, con la chiave sbagliata e con quella giusta, password chiesta in modo interattivo, creazione, listato, rinomina, cancellazione, date, nomi non UTF-8, ripresa nei due sensi, due trasferimenti sulla stessa sessione, ognuno dei 9 cifrari e dei 6 MAC (con il server che rifiuta quelli spenti, a prova che viene offerto solo ciò che è scelto), compressione, i sei tipi di proxy, indirizzo locale e buffer, comandi di shell con stato d'uscita, server SFTP personalizzato, file da 40 MB |
| SFTP nel motore | 5 test puri (da sito salvato a connessione SSH: liste globali o del sito, ogni tipo di accesso, proxy generici sì e proxy FTP no, indirizzo `sftp://`) e 8 di laboratorio: release caricata su SFTP e riscaricata identica con navigazione, rinomina e cancellazione; release SFTP → glftpd e glftpd → SFTP attraverso questo computer, identica a ogni passaggio; relay da 9 MB interrotto a metà e ripreso (lettura dall'offset su SFTP, `REST` su glftpd); sorgente che rifiuta senza che alla destinazione venga chiesto nulla; due glftpd con "Indirect" che non vengono messi in contatto; chiave host chiesta una volta sola, accettata, e chiave cambiata che blocca senza inviare nulla; sito salvato con chiave privata, cifrari propri, compressione e proxy; comandi digitati che vanno alla shell |
| SFTP nell'interfaccia e nella CLI | 1 test dell'interfaccia in ogni lingua (campo della chiave privata solo per l'accesso con chiave; chiavi host al posto del certificato; "Dimentica") e 1 di laboratorio: domanda sulla chiave, rifiuto, accettazione, chiave salvata con il sito e ritrovata al riavvio, accesso con chiave senza che venga chiesta una password, chiave cambiata che non si accetta nemmeno rispondendo sì. 1 test di laboratorio che esegue `lightfxp queue run`: chiave non accettata con l'indicazione di `--host-key`, coda portata a termine, chiave cambiata, `--key`, chiave mancante |
| Descrizione delle opzioni | 4 test: ogni chiave delle impostazioni è descritta nella sezione in cui il file la contiene, con un tipo che corrisponde al valore reale (casella, numero, testo, elenco, scelta tra alternative esistenti); etichetta ricavata dal nome di FlashFXP; ogni opzione per sito appartiene a un gruppo |
| Finestra Preferenze | 6 test: ogni opzione, sezione, gruppo e alternativa ha un'etichetta propria in ognuna delle sei lingue (oltre 2000 controlli); ogni sezione si disegna in ogni lingua; cercando l'etichetta di ognuna delle circa 270 opzioni la si trova sullo schermo, in inglese e in italiano; una casella cambiata con un clic, poi testo, numero, scelta ed elenco applicati con "Applica" e ritrovati su disco al riavvio, con lingua e tema che seguono subito; un valore non valido non viene salvato e la finestra resta aperta; "Annulla" non cambia nulla; "Ripristina" riguarda solo la sezione mostrata; valori strutturati che vanno in testo e tornano identici |
| Opzioni dell'interfaccia applicate | 3 test puri (ordinamento per ognuna delle sette colonne nei due versi, cartelle in cima e collegamenti raggruppati in tutte le combinazioni; dimensioni e velocità nei tre formati ciascuna, compresi zero e il massimo) e 2 dell'interfaccia: pannello locale che parte dalla cartella di download predefinita, Site Manager aperto all'avvio se richiesto, lista riordinata subito al cambio delle preferenze e uguale dopo un nuovo listato, dimensioni scritte nei tre formati, coda e finestra di stato nascoste una alla volta; righe del log con orario e con etichetta del lato solo se richiesti |
| Spazio libero prima del download | 1 test puro e 1 contro il server interno: un file che non entrerebbe non viene nemmeno richiesto al sito e non lascia file vuoti; con l'opzione spenta il download viene tentato; uno spazio libero sconosciuto non blocca |
| Log su file | 6 test puri (date dai secondi, anni bisestili compresi; nessun file se il log è spento o non accade nulla; sessione in una cartella propria o in due file con nome; ognuno degli otto interruttori spento a turno; limite di dimensione rispettato e detto una volta sola; conservazione delle sole sessioni più recenti con 0 = illimitato, senza toccare altri file) e 1 dell'interfaccia contro il server interno: dialogo registrato senza password, dialogo degli upload escluso, esito di download, upload e file saltato, un riepilogo per ogni esecuzione della coda, nulla più scritto dopo lo spegnimento |
| Gestore delle chiavi | 3 test puri (chiave nuova di ogni tipo rapido usabile e descritta senza mostrarla, due chiavi mai uguali; chiave protetta sbloccata all'import, passphrase mancante o sbagliata rifiutata; ciò che non è una chiave rifiutato) e 1 dell'interfaccia in sei lingue: senza vault nulla si può creare e viene detto; chiave generata e ritrovata per nome; nome vuoto o già usato rifiutato senza toccare la chiave esistente; import da file, file non valido o inesistente; chiave pubblica mostrata; eliminazione; il file del vault non contiene la chiave in chiaro; al riavvio le chiavi ricompaiono solo dopo lo sblocco |
| Comandi personalizzati nell'interfaccia | 1 test contro il server interno: set di glftpd presente alla prima esecuzione; comando senza domande inviato subito al sito del pannello attivo; comando con domanda disegnato in sei lingue, rinuncia che non invia nulla, risposta inserita nella riga inviata; comando sugli elementi selezionati rifiutato senza selezione; `RNFR`/`RNTO` insieme con il file davvero rinominato; comandi propri salvati su disco, quelli senza nome o testo scartati; `&cd`, `Delay`, `List` eseguiti in ordine; passo non disponibile segnalato nel log; elenco salvato ritrovato al riavvio e elenco svuotato che resta vuoto |
| Confronto e navigazione sincronizzata | 1 test puro (file uguali, con maiuscole diverse, con dimensione diversa, mancanti, cartella dove l'altro lato ha un file; liste identiche e lista vuota) e 1 dell'interfaccia contro il server interno: selezione delle differenze nei due pannelli; pannelli indipendenti quando la sincronizzazione è spenta; con la sincronizzazione entrano, scendono e risalgono insieme; una cartella presente da un solo lato viene aperta solo lì, senza errori |
| Cartella con centomila voci | 1 test: 100 000 righe ordinate per ognuna delle sette colonne nei due versi (ogni ordinamento sotto i 3 s in una compilazione di debug su una macchina carica, le cartelle sempre in cima) e disegnate senza che un fotogramma superi i 250 ms: è il criterio della fase 10 |
| Pacchetti | 5 test puri (versione e toolchain lette dal workspace; file necessari presenti; `Info.plist` coerente con i nomi dei file del bundle; lo script per Windows costruisce entrambi i programmi con le versioni bloccate e rifiuta librerie non di sistema prima di creare l'installer; il pacchetto macOS dice dove può essere fatto) e 1 sul nome dei motori grafici. Prova manuale sotto Wine dell'installer di Windows: installazione, voci di menu, `lightfxp.exe` contro glftpd in TLS con giro completo di un file, interfaccia con Vulkan e OpenGL, disinstallazione. Il `.dmg` non è mai stato costruito |
| Colori, evidenziazioni, uscita, tasto Tab | 3 test puri (colori scritti come `#rrggbb`, `rrggbb` e `#rgb`, testi che non sono colori; le preferenze sostituiscono solo i colori che nominano, nei due temi; un nome è segnato prima dalla skiplist e poi dalla prima evidenziazione che corrisponde) e 2 dell'interfaccia: colori ed evidenziazioni letti dalle preferenze, evidenziazione senza colore leggibile scartata, tutto disegnato da connessi e da disconnessi; chiusura della finestra chiesta in sei lingue quando la coda non è vuota, "Annulla" che fa richiedere di nuovo, "Esci" che non chiede più, nessuna domanda con la conferma spenta; Tab che alterna il pannello attivo; connessione rapida ricordata solo se le preferenze lo dicono |
| Editor di regole, skiplist ed evidenziazioni | 1 test dell'interfaccia in sei lingue: righe aggiunte con il loro pulsante e con i valori di partenza giusti; riga spostata in alto e riga eliminata; regole, skiplist ed evidenziazioni applicate nell'ordine mostrato e ritrovate nelle impostazioni in uso; liste dei file marcate di conseguenza. Il controllo di accessibilità del rendering verifica che ogni casella abbia un nome |
| Profili proxy nell'interfaccia | 2 test: profilo aggiunto con i valori di partenza, modificato, reso predefinito, rimosso, disegnato in sei lingue; password salvata nel vault sotto il nome del profilo e mai nel file delle impostazioni, non salvata (e detto) se il vault è chiuso, casella vuota che lascia quella esistente; proxy che chiede la password: domanda alla connessione, rinuncia che non ricorda nulla, risposta ricordata fino alla chiusura e mai scritta su disco |
| Tutte le opzioni per sito nel Site Manager | 1 test: ognuna delle opzioni per sito senza una riga scritta a mano si trova cercandone l'etichetta; ogni scheda si disegna, SFTP compresa; un'opzione numerica presa in carico con "Personalizzato" parte dal valore ereditato; disegnare non modifica nulla |
| Operazioni sui file dai pannelli | 1 test del motore su un pannello locale e uno remoto: cartella creata, nome già usato segnalato, rinomina, spostamento in un'altra cartella, file e cartella piena eliminati insieme, elemento inesistente segnalato, "Enter folder after create". 1 test dell'interfaccia sugli stessi due pannelli: la conferma nomina ciò che sta per essere eliminato e si disegna in sei lingue, "Annulla" non tocca nulla, senza conferma l'eliminazione è immediata, la rinomina parte dal nome esistente e un nome vuoto o invariato non fa nulla, nuova cartella, menu del clic destro che seleziona la riga sotto il puntatore, riga dei comandi diretti |
| Import da FlashFXP | 15 test puri (lettore INI tollerante con UTF-8, UTF-16 e Latin-1, limiti contro file ostili, file sotto password dell'applicazione riconosciuto; password: esempi calcolati a mano dal codice pubblicato, andata e ritorno di nove password con sette semi, campi non validi; siti con gruppi dai separatori nel nome, chiavi sconosciute contate, password illeggibile che non costa il sito, conversione in sito con tipo dedotto dalla porta; code con ogni forma di riga, azioni e righe malformate escluse e contate, collegamento ai siti), 4 su una cartella intera (nulla viene toccato, gruppi creati, password consegnate a parte e mai nel file dei siti, secondo import che non sostituisce nulla, cartella non di FlashFXP), 2 che eseguono il programma (anteprima, import senza vault, con vault, con master password sbagliata; nessuna password nell'output) e 1 dell'interfaccia in sei lingue. I file di prova sono costruiti seguendo la documentazione: nessun file scritto da FlashFXP è ancora disponibile |
| Server senza porte libere | 2 test con un server di prova: `PASV` rifiutato con 425 e richiesto di nuovo fino a cinque volte, poi creduto |
| Ancora nulla | La modalità attiva non è provata contro i server del laboratorio (vedi 08). Le versioni 4-6 di SFTP e l'agente su Windows non sono provati |
