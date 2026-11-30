# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Sessione
menu-session-quick-connect = Connessione rapida…
menu-session-new = Nuova sessione
menu-session-exit = Esci
tray-show = Mostra LightFXP
menu-sites = Siti
menu-sites-manager = Gestione siti…
menu-sites-key-manager = Gestione chiavi…
menu-sites-import = Importa siti…
menu-queue = Coda
menu-queue-transfer = Trasferisci la coda
menu-queue-load = Carica coda…
menu-queue-save = Salva coda…
menu-queue-clear = Svuota la coda
menu-commands = Comandi
menu-commands-raw = Comando diretto…
menu-commands-edit = Modifica comandi…
menu-tools = Strumenti
menu-tools-compare = Confronta cartelle
menu-tools-find = Cerca file sul server…
menu-tools-sync-browsing = Navigazione sincronizzata
menu-tools-schedule = Pianificazione…
menu-tools-preferences = Preferenze…
menu-view = Visualizza
menu-view-theme-dark = Tema scuro
menu-view-theme-light = Tema chiaro
menu-view-language = Lingua
menu-view-status = Finestra di stato
menu-view-queue = Finestra della coda
menu-view-raw = Riga dei comandi diretti
menu-view-graph = Grafico dei trasferimenti
menu-view-left-tree = Albero delle cartelle a sinistra
menu-view-right-tree = Albero delle cartelle a destra
tree-expand = Mostra le cartelle in { $name }
tree-collapse = Nascondi le cartelle in { $name }
menu-more = Altri
log-view-session = Sessione
log-view-transfers = Trasferimenti ed errori
graph-now = Velocità ora: { $speed }. Cima del grafico: { $top }.
graph-hint = { $speed }, { $seconds } s fa
menu-help = Aiuto
menu-help-about = Informazioni su { -brand }
menu-help-updates = Controlla aggiornamenti…
updates-title = Aggiornamenti
updates-checking = Ricerca di una versione più recente…
updates-available = È disponibile LightFXP { $version }. Questa è la { $running }.
updates-latest = Questa è la versione più recente ({ $running }).
updates-failed = Non è stato possibile controllare gli aggiornamenti: { $reason }
updates-open = Apri la pagina di download

## Actions

action-ok = OK
action-cancel = Annulla
action-connect = Connetti
action-disconnect = Disconnetti
action-abort = Interrompi
action-refresh = Aggiorna
action-transfer = Trasferisci
action-queue = Accoda
action-save = Salva
action-close = Chiudi

## Toolbar

toolbar-quick-connect-hint = host:porta oppure indirizzo ftp://, ftpes://, sftp://
transfer-mode = Modalità di trasferimento
transfer-mode-auto = Automatica
transfer-mode-binary = Binaria
transfer-mode-ascii = ASCII

## File panes

pane-local = Locale
pane-queue = Coda
pane-status = Stato
pane-not-connected = Non connesso
pane-secure = Connessione cifrata ({ $protocol })
pane-insecure = Connessione non cifrata
pane-path-hint = Percorso della cartella
pane-summary = Cartelle: { $folders } · File: { $files } · { $size }
pane-selected = { $count } selezionati · { $size }
column-name = Nome
column-size = Dimensione
column-modified = Modificato
column-permissions = Permessi
column-owner = Proprietario

## Queue

queue-items =
    { $count ->
        [one] { $count } elemento in coda
       *[other] { $count } elementi in coda
    }
queue-column-route = Tragitto
queue-column-progress = Avanzamento
queue-kind-download = Download
queue-kind-upload = Upload
queue-kind-fxp = Da sito a sito
queue-state-pending = In attesa
queue-state-done = Completato
queue-state-failed = Non riuscito

## Status bar

status-idle = Inattivo
status-transferring = Trasferimento di { $name } a { $speed }

## Live session

queue-kind-copy = Copia locale
action-up = Cartella superiore
action-delete = Elimina
action-rename = Rinomina
action-new-folder = Nuova cartella
action-show-hidden = Mostra i file nascosti
action-copy-url = Copia URL
pane-connect = Collega
pane-connect-hint = Scegli cosa mostra questo pannello: i file di questo computer oppure un sito. Con un sito in ogni pannello i file passano direttamente da un sito all’altro (FXP).
pane-show-local = File di questo computer
pane-no-sites = Nessun sito salvato
about-description = Client FTP, FTPS, SFTP e da sito a sito (FXP)
about-version = Versione { $version }
about-licence = Software libero: puoi ridistribuirlo e modificarlo secondo i termini della GNU General Public License, versione 3 o successiva. È distribuito senza alcuna garanzia.
files-delete-one = Eliminare { $name }?
files-delete-many = Eliminare i { $count } elementi selezionati?
files-delete-note = Le cartelle vengono eliminate con tutto il loro contenuto.
files-delete-bin = Vanno nel cestino di questo computer.
files-rename-label = Nuovo nome
files-new-folder-label = Nome della cartella
raw-command-hint = Comando diretto per il pannello attivo
toolbar-password-hint = Password
certificate-title = Certificato sconosciuto
certificate-question = Il server { $host } ha presentato un certificato non attendibile.
certificate-reason = Motivo: { $reason }
certificate-fingerprint = Impronta SHA-256
certificate-trust = Considera attendibile e connetti
encryption-title = Cifratura obsoleta
encryption-question = Il server { $host } offre solo una cifratura che non è più considerata sicura.
encryption-explanation = Non ha versioni del protocollo né cifrari in comune con quelli che LightFXP usa di norma. Il motore legacy (OpenSSL) può ancora raggiungerlo con versioni di TLS e cifrari vecchi, che proteggono meno ciò che passa sulla connessione.
encryption-kept = La scelta viene salvata con il sito: Gestione siti, TLS, versione minima del protocollo.
encryption-once = La scelta vale solo per questa connessione.
encryption-accept = Connetti comunque
hostkey-title = Chiave host sconosciuta
hostkey-question = Il server SFTP { $host } ha presentato una chiave host mai vista prima.
hostkey-changed-title = Chiave host cambiata
hostkey-changed-text = La chiave host di { $host } non è quella accettata in precedenza. Qualcuno potrebbe intercettare la connessione, quindi non è stato inviato nulla. Se il sito ha davvero cambiato chiave, dimentica quella vecchia nel Gestore siti e riconnettiti.
status-address-invalid = Indirizzo del sito non valido: { $reason }

menu-queue-stop = Ferma dopo il trasferimento in corso
queue-kind-action = Azione
queue-state-skipped = Saltato
queue-remove = Rimuovi dalla coda
queue-move-top = Sposta in cima
queue-move-up = Sposta su
queue-move-down = Sposta giù
queue-move-bottom = Sposta in fondo
queue-open-source = Apri la cartella di origine
queue-open-target = Apri la cartella di destinazione
queue-reset = Riprova
queue-mark-failed = Segna come non riuscito
queue-reset-all-failed = Riprova tutti i non riusciti
queue-clear-failed = Rimuovi tutti i non riusciti
queue-confirm-remove =
    { $count ->
        [one] Rimuovere questo elemento dalla coda?
       *[other] Rimuovere { $count } elementi dalla coda?
    }
queue-confirm-clear = Rimuovere tutto dalla coda?
ask-title = Il file esiste già
ask-question = { $name } è già presente nella destinazione.
ask-source = Sorgente: { $size }
ask-target = Destinazione: { $size }
ask-timeout = Senza risposta viene sovrascritto dopo { $seconds } s.
ask-overwrite = Sovrascrivi
ask-resume = Riprendi
ask-rename = Rinomina quello vecchio
ask-skip = Salta

import-title = Importa da FlashFXP
import-folder = Cartella dati di FlashFXP (quella con Sites.dat)
import-look = Esamina
import-go = Importa
import-found = Trovati: { $sites } siti, { $quick } connessioni rapide, { $queues } code.
import-done = Importati { $sites } siti. { $passwords } password sono ora nel vault.
import-no-vault = { $passwords } password non sono state importate: il vault è bloccato o non esiste. Sbloccalo e importa di nuovo.
import-left-out = Escluso: { $name } ({ $reason })
import-not-understood = { $file }: impostazioni non ancora comprese e non importate: { $names }
import-queue-saved = Coda { $name } salvata tra le code.
import-warning = FlashFXP conserva le password in una forma che chiunque può leggere. Quando tutto è qui, elimina la copia dei suoi file.

proxy-password-title = Password del proxy
proxy-password-question = Il proxy { $proxy } richiede la sua password.

keys-title = Gestore chiavi
keys-empty = Ancora nessuna chiave.
keys-locked = Le chiavi sono conservate nel vault: sbloccalo, o crealo, per gestirle.
keys-name = Nome
keys-kind = Tipo
keys-generate = Genera
keys-import = Importa
keys-file = File della chiave
keys-passphrase = Passphrase del file, se ne ha una
keys-public = Chiave pubblica: copia questa riga tra le chiavi autorizzate del sito
keys-show-public = Mostra chiave pubblica
keys-name-taken = Esiste già una chiave con questo nome.
keys-no-name = La chiave deve avere un nome.
keys-done = La chiave { $name } è nel vault.

commands-title = Comandi personalizzati
commands-command = Comando
commands-menu = Menu (livelli separati da /)
commands-shortcut = Scorciatoia
commands-add = Aggiungi un comando
commands-unsupported = "{ $step }" in un comando personalizzato non è ancora disponibile.
commands-run = Esegui

exit-title = Uscire da LightFXP?
exit-during-transfer = È in corso un trasferimento: uscendo ora viene interrotto.
exit-with-queue = Ci sono ancora elementi in coda.
exit-confirm = Esci

## Server file search

search-title = Trova file sul server
search-site = Sito: { $site }
search-name = Nome
search-look-in = Cerca in
search-type = Tipo
search-type-all = File e cartelle
search-type-files = File
search-type-folders = Cartelle
search-size-least = Dimensione minima (KB)
search-size-most = Dimensione massima (KB)
search-depth = Profondità (0 = senza limite)
search-follow-links = Segui i collegamenti a cartelle
search-date = Modificato:
search-date-all = in qualsiasi momento
search-date-days = negli ultimi giorni:
search-date-months = negli ultimi mesi:
search-date-between = tra
search-date-from = dal
search-date-to = al
search-start = Cerca
search-stop = Ferma
search-looking = Cerco in { $folder }
search-ended = { $found } trovati in { $folders } cartelle
search-ended-stopped = Fermata: { $found } trovati in { $folders } cartelle
search-unreadable = { $count } cartelle non si sono potute elencare
search-bad-number = Dimensioni, profondità e quantità devono essere numeri interi.
search-bad-date = Le date si scrivono come AAAA-MM-GG.
search-no-site = Collega prima un pannello a un sito.
search-go-to = Vai alla cartella
search-column-folder = Cartella

## Schedule of the queue

schedule-title = Pianifica la coda
schedule-about = La coda parte da sola nel momento indicato, purché LightFXP sia in esecuzione.
schedule-start = Avvia il
schedule-at = alle
schedule-on-complete = A trasferimento completato
schedule-as-preferences = Come dicono le preferenze
schedule-stop = Ferma la coda se non è completata entro il
schedule-set = Pianifica
schedule-remove = Rimuovi la pianificazione
schedule-in-force = La coda parte il { $date } alle { $time }
schedule-in-force-stop = e viene fermata il { $date } alle { $time } se non ha finito
schedule-none = Nessuna pianificazione: la coda parte quando la avvii.
schedule-bad-moment = Le date si scrivono come AAAA-MM-GG e gli orari come HH:MM.
schedule-stop-before-start = La coda non può essere fermata prima di essere avviata.

## View and edit

action-view = Visualizza
action-edit = Modifica
menu-tools-edits = File in modifica…
menu-tools-clipboard = Monitor degli indirizzi copiati
clipboard-title = Indirizzo copiato
clipboard-ask = È stato copiato l’indirizzo di un sito, ed entrambi i pannelli sono in uso. Collegare il pannello destro a quell’indirizzo? Il sito che mostra ora verrà lasciato.
clipboard-connect = Collega il pannello destro
clipboard-ignore = Ignora
clipboard-taken = Indirizzo copiato: { $address }
clipboard-queued = Indirizzo copiato: { $name } aggiunto alla coda
clipboard-not-found = Indirizzo copiato: { $name } non c’è
edits-title = File in modifica
edits-none = Nessun file di un sito è aperto per essere visualizzato o modificato.
edits-state-fetching = In arrivo
edits-state-unchanged = Aperto
edits-state-changed = Modificato qui
edits-state-uploading = In caricamento
edits-state-uploaded = Caricato
edits-state-failed = Non riuscito
edits-upload = Carica
edits-open = Apri
edits-forget = Dimentica
edits-history = Modificati in precedenza
edits-clear-history = Svuota
edits-changed-title = File modificato
edits-changed-question = { $name } è stato salvato. Caricarlo su { $site }?
edits-not-now = Non ora
edits-site-gone = Il pannello non mostra più { $site }: ricollegalo per caricare.
edits-open-failed = Impossibile aprire: { $reason }
text-read-only = Sola lettura
text-not-text = Non è testo: mostrato come si può, e non modificabile qui.
text-too-large = Troppo grande per essere mostrato qui.
text-unreadable = Il file non si è potuto leggere.

## Space used on a server

menu-tools-space = Spazio usato sul server…
space-title = Spazio usato sul server
space-start-in = Parti da
space-calculate = Calcola
space-total = { $files } file in { $folders } cartelle: { $size }
space-stopped = Fermato prima della fine: i numeri sono di ciò che è stato contato.
space-files-here = (file in questa cartella)
space-column-files = File
space-column-folders = Cartelle
space-no-folder = Indica da quale cartella partire.
search-busy = Su questo sito è già in corso una ricerca: attendi che finisca oppure fermala.

## Queues kept as files

queue-restore-title = Coda dell'ultima volta
queue-restore-question =
    { $count ->
        [one] L'ultima volta è rimasto un elemento in coda. Rimetterlo?
       *[other] L'ultima volta sono rimasti { $count } elementi in coda. Rimetterli?
    }
queue-restore-yes = Ripristina
queue-restore-delete = Eliminali
queue-restore-later = Non ora
queue-restore-delete-question = Eliminare la coda rimasta dall'ultima volta? Non si può annullare.
queue-delete-saved-question = Eliminare la coda salvata { $name }? Non si può annullare.
queue-delete-saved-go = Elimina
queue-save-title = Salva coda
queue-save-name = Nome
queue-save-empty = La coda è vuota: non c'è nulla da salvare.
queue-save-no-folder = Questo profilo non è tenuto su disco: non c'è dove salvare una coda.
queue-save-bad-name = Un nome è fatto di lettere, cifre, spazi, punti, trattini e trattini bassi.
queue-saved =
    { $count ->
        [one] Un elemento salvato come { $name }
       *[other] { $count } elementi salvati come { $name }
    }
queue-load-title = Carica coda
queue-load-none = Nessuna coda salvata.
queue-load-go = Carica

## End of the queue, and the welcome of a site

completion-title = Coda completata
completion-question = { $action } tra { $seconds } secondi.
completion-now = Fallo ora
login-message-title = Messaggio da { $site }
