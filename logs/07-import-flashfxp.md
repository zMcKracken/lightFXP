# 07 — Import da FlashFXP

Obiettivo (decisione D6): portare in LightFXP un'installazione FlashFXP esistente, cioè siti con tutte le opzioni e le password, connessioni rapide, segnalibri, code, skiplist, evidenziazioni, comandi personalizzati, statistiche e preferenze globali.

Le fonti di ciò che segue sono nell'inventario (04, sezione 10). Lì ogni affermazione ha il suo marcatore di affidabilità.

## Cosa si sa già

### Dove stanno i file

Cartella predefinita: `%APPDATA%\FlashFXP\<versione maggiore>\`, per esempio `%APPDATA%\FlashFXP\5\`. Le edizioni portabili tengono tutto accanto all'eseguibile. Il registro di Windows può reindirizzare la cartella o i singoli file, ma l'import lavora su una cartella indicata dall'utente e non legge il registro: così funziona anche su macOS e Linux partendo da una copia dei file.

| File | Formato | Contenuto | Stato |
|------|---------|-----------|-------|
| `Sites.dat` | INI | Siti del Site Manager | Struttura nota, nomi delle chiavi in gran parte da ricavare |
| `Quick.dat` | INI | Connessioni rapide | Come `Sites.dat` |
| `FlashFXP.ini` | INI | Preferenze globali | Alcune chiavi documentate (04 §10.5), il resto da ricavare |
| `bookmarks.dat` | INI | Segnalibri per sito | Da ricavare |
| `Skiplist.dat` | INI | Skiplist globale | Da ricavare |
| `Favorite.dat` | INI | Evidenziazioni (maschera e colore) | Da ricavare |
| `Stats.dat` | INI | Statistiche per sito | Da ricavare |
| `cmdv2.dat` | non noto | Comandi personalizzati | Da analizzare |
| `schedule.dat` | non noto | Attività pianificate | Da analizzare |
| `cert.dat` | binario | Certificati X.509 e chiavi SSH | Da analizzare; in alternativa si esportano dal Key Manager |
| `*.fqf` | testo | Code | Formato documentato per intero |
| `*.ftp` | XML | Siti esportati dal Site Manager | Schema da ricavare da un campione |
| `*.fbk` | contenitore | Backup completo | Da analizzare; contiene gli altri file |

### Password dei siti

Senza la protezione con password dell'applicazione, `Sites.dat` è un INI in chiaro. Ogni sezione è un sito e il nome della sezione è il nome del sito, con il gruppo codificato nel nome tramite caratteri separatori. Chiavi verificate: `IP`, `port`, `user`, `pass`.

Il campo `pass` è una stringa esadecimale. La decodifica è nota e pubblica (modulo open source di Metasploit, confermato da una segnalazione del 2011): XOR con la chiave fissa `yA36zA48dEhfrvghGRg57h5UlDv3`, uguale per tutte le installazioni, con una catena di differenze tra byte consecutivi.

```
bytes  = decodifica esadecimale di pass
per i da 0 a len(bytes) - 2:
    x = bytes[i + 1] XOR chiave[i mod len(chiave)]
    d = x - bytes[i]
    se d < 0: d = d + 255
    carattere i-esimo della password = d
```

Punti da confermare sui campioni prima di fidarsi: il comportamento con password più lunghe della chiave (la formula sopra presume che la chiave si ripeta), con password molto corte, con caratteri non ASCII, e l'aggiunta di 255 anziché 256, che è riportata così dalla fonte. Una segnalazione parla di "varianti" tra implementazioni.

Questa non è crittografia: chiunque abbia il file legge le password. L'import le sposta subito nel vault di LightFXP e la guida per l'utente lo dice chiaramente, suggerendo di cancellare la copia dei file dopo l'import.

### Protezione con password dell'applicazione

Se in FlashFXP è attiva la "Application Password Protection", `Sites.dat` e `FlashFXP.ini` sono cifrati per intero con un cifrario a blocchi e una chiave derivata dalla password dell'utente. L'algoritmo non è documentato.

Scelta: **questo caso non si decifra.** L'import riconosce il file cifrato (non contiene sezioni INI leggibili) e spiega come procedere: aprire FlashFXP, togliere la password da Sites > Security, ripetere l'import. In alternativa l'utente può esportare i siti dal Site Manager in un file `.ftp`. Decifrare richiederebbe di analizzare l'eseguibile di FlashFXP, lavoro sproporzionato rispetto a due clic dell'utente.

### Code `.fqf`

Formato documentato nella guida. Righe separate da CR LF, campi separati dal byte `0x01`:

| Campo | Valori |
|-------|--------|
| Tipo | `0` file, `1` cartella, `2` azione su file, `3` azione su cartella, `4` altra azione |
| Direzione | `0` →, `1` ←, `2`–`5` varianti tra i due pannelli, da `10` in su elemento fallito |
| Host sorgente, host destinazione | `-` per il lato locale; un sito ha il prefisso `0x02`; i file scritti da FlashFXP hanno `0x03`, otto cifre esadecimali di hash e poi il nome del sito |
| File sorgente, file destinazione | Percorso completo |
| Dimensione | In byte |

Il nome del sito nella coda è il nome della sezione in `Sites.dat`: le code si importano dopo i siti e si collegano per nome. Un elemento che cita un sito non importato resta in coda segnato come non risolto.

## Cosa manca e come si ottiene

Quasi tutto ciò che manca sono **nomi di chiavi**, non algoritmi. Si ricava confrontando file prodotti da FlashFXP con valori noti.

1. Installare FlashFXP 5.4 (su Windows o sotto Wine) senza password dell'applicazione.
2. Creare un sito per ogni tipo di connessione (FTP, SFTP, FTPS implicito, `AUTH SSL`, `AUTH TLS`) lasciando tutto ai valori predefiniti. Salvare una copia di tutta la cartella dati: sono i valori di default.
3. Cambiare **una opzione alla volta** tra quelle dell'inventario 04 §2 e salvare di nuovo. La differenza tra due copie dà il nome della chiave e la codifica del valore. Stessa tecnica per le preferenze globali (04 §1) su `FlashFXP.ini`.
4. Creare gruppi annidati, segnalibri, voci di skiplist, evidenziazioni, comandi personalizzati, un'attività pianificata, e salvare una coda con elementi di ogni tipo.
5. Usare password di prova che coprano i casi limite: vuota, un carattere, più lunga di 28 caratteri, con caratteri accentati e cirillici.
6. Esportare un sito e un gruppo in `.ftp` per ricavare lo schema XML.
7. Attivare la password dell'applicazione e salvare un'ultima copia: serve solo per il test di riconoscimento del file cifrato.

Tutti i dati sono finti. I file campione entrano nel repository come materiale di test.

Questa procedura chiude anche diverse lacune dell'inventario (posizione delle opzioni nelle schede della 5.x, valori predefiniti, regole di trasferimento predefinite): conviene eseguirla una volta sola e trarne entrambe le cose. Automatizzare i passi 2–4 guidando l'interfaccia di FlashFXP è possibile ma non indispensabile: una sessione manuale di un paio d'ore basta.

Chi la esegue è una questione aperta (08): servono un Windows o Wine e l'installer di FlashFXP, che è software commerciale con periodo di prova.

## Come funzionerà l'import

Procedura guidata in quattro passi, disponibile anche da CLI (`lightfxp import flashfxp <cartella>`).

1. **Sorgente.** L'utente indica la cartella dati di FlashFXP, un backup `.fbk` o un file `.ftp`. Su Windows viene proposta la cartella predefinita se esiste.
2. **Analisi.** Lettura di tutti i file senza scrivere nulla. Ogni chiave riconosciuta viene tradotta con la mappa opzione FlashFXP → chiave LightFXP (fase 6). Le chiavi sconosciute non bloccano: finiscono nel rapporto.
3. **Anteprima.** Elenco di siti, gruppi, segnalibri, code e comandi trovati, con la possibilità di escluderne. Conflitti di nome con siti già presenti: salta, rinomina o sostituisci.
4. **Scrittura e rapporto.** Le password vanno nel vault, il resto nei file di configurazione. Il rapporto elenca cosa è stato importato, cosa è stato adattato (per esempio un sito con SSLv3 diventa "legacy") e cosa è stato ignorato perché non ha un equivalente.

Regole:

- L'import non modifica mai i file di FlashFXP.
- Un file danneggiato o malevolo non deve far cadere il programma: i lettori hanno gli stessi vincoli dei parser di rete e i loro bersagli di fuzzing.
- I siti importati che richiedono impostazioni deboli (SSLv3, TLS 1.0, cifrari personalizzati, verifica del certificato disattivata) vengono importati ma segnalati, e non si collegano finché l'utente non conferma il profilo legacy.
- Le attività pianificate di FlashFXP si appoggiano all'utilità di pianificazione di Windows: si importa la definizione, non la registrazione nel sistema.

## Ciò che non si importa

| Elemento | Motivo |
|----------|--------|
| File cifrati con la password dell'applicazione | Algoritmo non documentato; l'utente disattiva la protezione o esporta in `.ftp` |
| Chiave di licenza (`flashfxp.key`) | Non riguarda LightFXP |
| Temi della barra degli strumenti (`.ffxptheme`) | L'interfaccia è diversa |
| File di lingua (`.ulf`, `.dlf`) | LightFXP ha le proprie traduzioni |
| Cache delle cartelle, log, cronologia delle modifiche | Dati temporanei |
| Disposizione di finestre, colonne e pannelli | L'interfaccia è diversa; colori ed evidenziazioni invece si importano |
