# 05 — Laboratorio Docker

Il laboratorio è una rete Docker Compose con server FTP veri, su cui LightFXP viene provato: FTP, FTPS esplicito e implicito, FXP in chiaro e protetto da TLS, un server SFTP e un server FTPS volutamente obsoleto.

Vive nella cartella [`lab/`](../lab/). Questo documento riassume cosa contiene e cosa ha insegnato costruirlo. Le note complete della ricerca, con le sequenze esatte di comandi e risposte, sono in inglese in [`lab/NOTES.md`](../lab/NOTES.md); l'output catturato durante le prove è in [`lab/reference/`](../lab/reference/).

Stato al 2026-11-29: costruito, avviato da zero dalla copia nel repository e verificato. Tutti gli endpoint FTP e FTPS superano la prova di login, upload, download e listato; quattro FXP di controllo (in chiaro, `SSCN`, `CPSV`, glftpd verso ProFTPD) riescono.

## Server

| Servizio | Software | Porte | Utente | A cosa serve nei test |
|----------|----------|-------|--------|-----------------------|
| `gl1` | glftpd 2.17, configurazione originale | 1337, 990 implicito | `tester` (siteop) | Bersaglio principale. Mostra il difetto di troncamento descritto sotto |
| `gl2` | glftpd 2.17 con `SSL_CLEAN_SHUTDOWN 1` | 1337, 990 implicito | `tester` | Secondo capo dell'FXP. Mittente senza il difetto |
| `proftpd` | ProFTPD 1.3.8c | 21, 990 implicito | `tester` | Insieme completo di estensioni: `MLSD`, `MFMT`, checksum, `MODE Z`, `CCC`, `SSCN` senza `CPSV` |
| `pureftpd` | Pure-FTPd 1.0.50 | 21 | `tester` | Accetta l'FXP ma non ha né `SSCN` né `CPSV`. Login lento (circa 2 secondi) |
| `vsftpd` | vsftpd 3.0.5 | 21, 990 implicito | `tester` | Solo `LIST`. Non annuncia `AUTH TLS` in `FEAT` pur supportandolo |
| `drftpd` + `drftpd-slave` | DrFTPD 4.0.12-beta2 | 2121 | `drftpd` | `PRET` obbligatorio, risposta `227` su più righe, dati su un host diverso da quello di controllo |
| `legacy` | ProFTPD con crittografia obsoleta | 21, 990, 2121 | `tester` | Percorso OpenSSL per i siti legacy. Rifiuta l'FXP. Niente `FEAT` sulla porta 21 |
| `sftp` | OpenSSH 10 | 22 | `tester` o chiave | SFTP |

Le password sono uguali ai nomi utente: è materiale di prova. Indirizzi fissi sulla rete `10.213.77.0/24`, intervalli di porte passive distinti per server, nessuna porta pubblicata sulla macchina.

Il server `legacy` ha tre porte, una per ciascun tipo di arretratezza:

| Porta | Cosa accetta | Cosa deve succedere con il backend predefinito (rustls) |
|-------|--------------|----------------------------------------------------------|
| 21 esplicito | Solo TLS 1.0 e 1.1 | Rifiuto per versione di protocollo |
| 990 implicito | Solo TLS 1.0 | Rifiuto per versione di protocollo |
| 2121 esplicito | TLS 1.2 ma solo scambio di chiavi RSA e cifrari CBC | Rifiuto per mancanza di cifrari comuni: la versione va bene, i cifrari no |

Il certificato di `legacy` è firmato con SHA-1 di proposito.

## Uso

```sh
cargo xtask lab up gl1 gl2        # avvia solo i server indicati (tutti se non se ne indica nessuno)
cargo xtask lab smoke             # login, upload, download e listato su ogni endpoint
cargo xtask lab fxp gl1 gl2 sscn-act
cargo xtask lab down
```

Regole d'uso (decise dall'utente):

- Si accendono solo i container che servono al test in corso e si spengono alla fine. `drftpd` e il suo slave sono due processi Java: si avviano solo per i test che li riguardano.
- I file di prova sono piccoli (da 50 a 300 KB negli strumenti); il più grande previsto è di circa 90 MB e viene generato al momento.

Certificati e chiavi si generano in locale con `lab/gen-certs.sh` e non entrano nel repository. Non entra nel repository nemmeno alcun file di glftpd: l'immagine lo scarica dal sito ufficiale durante la build, controllandone l'impronta, e ricava la configurazione da quella contenuta nel pacchetto.

## glftpd in un container

Non esiste un'immagine aggiornata: la migliore tra quelle della comunità è ferma alla 2.16. L'immagine si costruisce quindi in locale dal pacchetto ufficiale, senza interazione. Tre cose sono indispensabili e non ovvie:

1. **`deny_fxp_private no *`.** Dalla 2.17 glftpd rifiuta per impostazione predefinita l'FXP verso indirizzi privati, e una rete Docker è fatta di indirizzi privati. Senza questa riga i due glftpd si rifiutano a vicenda con `500 Illegal PORT command: private network address disallowed` oppure `425 Transfers to private network addresses are disallowed`.
2. **`-I 0 -n 0` sulla riga di comando.** Senza, il banner arriva dopo 19 secondi, persi tra richiesta ident e DNS inverso.
3. **Avvio tramite xinetd.** glftpd non è un demone autonomo: ne parte un'istanza per ogni connessione.

glftpd 2.17 esiste solo per Linux x64. È software chiuso distribuito da un unico sito; la licenza nel pacchetto consente la ridistribuzione del binario con la sua nota.

Cosa glftpd **non** ha: `PRET`, `MLSD`/`MLST`, `MFMT` o altro modo di impostare la data, comandi di checksum, `MODE Z`, `CCC`, `CLNT`. `OPTS UTF8 ON` è rifiutato con la configurazione predefinita. Il listato da usare è `STAT -l` oppure `LIST`.

## Cosa cambia per LightFXP

Le prove hanno prodotto regole che il motore deve seguire. Sono già riportate nell'architettura (02).

### Chi fa da client TLS in un FXP protetto

Con `PROT P` su entrambi i server, tutti e due si comportano da server TLS sul canale dati e la connessione fallisce (glftpd risponde `435`, ProFTPD `425`, dopo un'attesa fino a 20 secondi). Uno dei due deve passare al ruolo di client: con `SSCN ON`, che si può mandare a uno qualunque dei due, oppure con `CPSV` al posto di `PASV` sul lato passivo.

| Server | `SSCN` | `CPSV` |
|--------|--------|--------|
| glftpd | sì | sì |
| DrFTPD | sì, ma solo dopo `PROT P` | sì, dopo `PRET` |
| ProFTPD | sì | no |
| Pure-FTPd | no | no |
| vsftpd | no | no |

Un FXP protetto è quindi possibile solo se almeno uno dei due server è glftpd, DrFTPD o ProFTPD. Tra Pure-FTPd e vsftpd esiste solo l'FXP con dati in chiaro.

### Il file troncato che nessuno segnala

Quando il server che **invia** fa da client TLS e chi riceve è ProFTPD, vsftpd o DrFTPD, il mittente risponde `226` (tutto bene) ma il destinatario risponde `426` e il file arriva troncato, per esempio 294.912 byte su 300.000. Succede con glftpd nella configurazione originale e con ProFTPD verso vsftpd. Non succede se glftpd ha `SSL_CLEAN_SHUTDOWN 1`, né nell'orientamento opposto.

La causa è stata individuata quando LightFXP stesso ha mostrato il difetto nei propri upload in TLS 1.3: chi invia chiudeva il socket senza aver letto i "ticket di sessione" che il destinatario spedisce dopo la negoziazione. Chiudere un socket con dati non letti produce un reset invece di una chiusura ordinata, e il reset distrugge i dati che il destinatario non ha ancora letto. È lo stesso meccanismo a cui si riferisce l'opzione `SSL_CLEAN_SHUTDOWN` di glftpd. LightFXP, dopo aver inviato tutto, legge fino alla chiusura dell'altro lato prima di chiudere.

Da qui tre regole:

1. **Il ruolo di client TLS va al server che riceve**, ogni volta che quel server lo consente: `SSCN ON` al destinatario, oppure `CPSV` al destinatario se è il lato passivo. In tutte le prove questo orientamento non ha mai troncato.
2. **Il successo di un FXP è la risposta `226` del destinatario più la dimensione corretta**, verificata con `SIZE` sul destinatario. Il `226` del mittente da solo non prova nulla.
3. Se il ruolo di client non può che andare al mittente, il trasferimento si fa lo stesso ma la verifica della dimensione è obbligatoria e un file corto si ritrasferisce.

### Altre regole ricavate

- **L'indirizzo dati può essere un altro host.** DrFTPD risponde a `PASV` con l'indirizzo dello slave, diverso da quello di controllo. Il controllo "l'indirizzo della `227` deve coincidere con quello del server" deve essere un'opzione per sito e non una regola fissa.
- **La `227` può essere su più righe**, con l'indirizzo sull'ultima (DrFTPD). Il parser cerca l'indirizzo in tutte le righe partendo dall'ultima.
- **`FEAT` non è affidabile.** vsftpd non annuncia `AUTH TLS` ma lo accetta: con TLS richiesto si prova `AUTH TLS` comunque. DrFTPD separa i fatti di `MLST` con virgole invece che con punti e virgola. Pure-FTPd annuncia `UTF8` ma rifiuta `OPTS UTF8 ON`.
- **Lo stato di `SSCN` va tenuto dal client.** glftpd risponde `200 SSCN:CLIENT METHOD` qualunque sia l'argomento.
- **`PRET` si manda solo se serve.** glftpd, ProFTPD e vsftpd lo rifiutano con `500`; DrFTPD lo pretende prima di `PASV` e di `CPSV`.
- **Su DrFTPD l'ordine è `PBSZ 0`, `PROT P`, poi `SSCN ON`.** Prima di `PROT P` risponde `500`.
- **Il timeout della risposta finale deve superare quello del server.** glftpd segnala un FXP fallito dopo 15 secondi.
- **Risposte da riconoscere e spiegare all'utente**: `435` (negoziazione TLS fallita sul canale dati), i due rifiuti di glftpd per indirizzi privati, `530 ... restricted to N simultaneous logins`, `553 File is being uploaded by ...`.
- **`226` non significa sempre "trasferimento finito".** glftpd risponde `226` anche a `SITE STAT`. Le risposte vanno associate al comando che le ha provocate.
- **La fine di un trasferimento su glftpd è un blocco di due righe** con statistiche: `226- [Ul: …] [Dl: …]` e `226  [Section: …]`.
- **Impostare la data di un file** dipende dal server: `MFMT` su ProFTPD e Pure-FTPd, `MDTM` con la data come argomento su vsftpd, impossibile su glftpd.
- **Riuso della sessione TLS sul canale dati**: lo pretendono, nella loro configurazione predefinita, solo ProFTPD e vsftpd. glftpd non lo richiede e non riprende la sessione nemmeno quando gli viene offerta.
- **Riconoscere il tipo di server**: `SYST` risponde `215 UNIX Type: L8` su tre server su cinque, quindi non basta. Servono il banner, la forma di `FEAT` e il testo delle risposte.

## Matrice FXP osservata

Cinque server (i due glftpd, ProFTPD, Pure-FTPd, vsftpd), 190 combinazioni provate, più otto con DrFTPD. In sintesi:

| Modalità | Risultato |
|----------|-----------|
| In chiaro | Riesce per tutte le coppie, con il lato passivo sia sul mittente sia sul destinatario |
| `PROT P` senza `SSCN` né `CPSV` | Fallisce per tutte le coppie |
| `PROT P` con `SSCN` o `CPSV`, client TLS sul destinatario | Riesce ovunque il destinatario lo supporti |
| `PROT P` con `SSCN` o `CPSV`, client TLS sul mittente | Riesce verso glftpd e Pure-FTPd; tronca verso ProFTPD, vsftpd e DrFTPD se il mittente è glftpd originale o ProFTPD |
| glftpd con glftpd | Riesce in ogni modalità protetta e in entrambe le direzioni |

Le tabelle complete, cella per cella, sono in `lab/NOTES.md` al paragrafo 4.4. Queste sono le attese contro cui verrà provato l'orchestratore FXP nella fase 5.

## Cosa manca al laboratorio

| Caso | Come si copre | Quando |
|------|---------------|--------|
| Riuso della sessione TLS obbligatorio | Una seconda istanza di ProFTPD o vsftpd con l'impostazione predefinita lasciata attiva | Fase 4 |
| Listati in stile DOS/IIS, risposte malformate, `227` con indirizzo sbagliato, nomi non UTF-8 | Un piccolo server programmabile per i casi che nessun demone reale produce | Fasi 2 e 3 |
| Server che rifiuta l'FXP solo da un lato | Variante di configurazione di vsftpd o glftpd | Fase 5 |
| TLS obbligatorio (login in chiaro rifiutato) | Variante di configurazione | Fase 4 |
| Matrice completa con DrFTPD | Estendere l'esecuzione della matrice | Fase 5 |
| IPv6, `MODE Z`, `CCC` seguito da trasferimenti, ripresa durante un FXP | Prove dedicate | Fasi 5 e 8 |

## Rischi

1. **rustls è stato provato contro i cinque server** (TLS esplicito 1.2 e 1.3, implicito, `AUTH SSL`): tutto passa, e la sessione di controllo viene ripresa sul canale dati proprio dove serve, su ProFTPD e vsftpd. Restano da provare un'istanza che imponga il riuso e l'errore esatto che rustls restituisce contro la porta 2121 di `legacy`.
2. **glftpd dipende da un solo sito e non ha sorgenti pubblici.** Una nuova versione può cambiare comportamento senza preavviso, come ha fatto la 2.17 con l'FXP verso indirizzi privati. L'impronta è fissata; a ogni aggiornamento si rieseguono le prove.
3. **DrFTPD è una beta di una settimana fa**, compilata dai sorgenti perché l'immagine pubblica non è scaricabile. Un rifiuto di `SSCN ON` è rimasto senza spiegazione. Il master va in crash se riceve una connessione mentre il suo script di avvio sta ancora registrando le maschere IP: il laboratorio lo dichiara pronto solo a inizializzazione conclusa.
4. **La causa del troncamento non è stata analizzata** oltre al fatto che lo spegnimento TLS bidirezionale lo evita. Non è stato provato se TLS 1.2 ne sia immune.
5. **I server Debian sono una o due versioni indietro** rispetto ai rilasci originali di ProFTPD e Pure-FTPd.
6. Non verificati: l'accesso SFTP con password (quello con chiave sì) e lo strumento `featprobe.py` dopo l'ultima modifica.
