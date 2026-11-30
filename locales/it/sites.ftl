# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Gestione siti
sites-search-hint = Cerca siti
sites-new-site = Nuovo sito
sites-new-group = Nuovo gruppo
sites-options-search-hint = Cerca opzioni
sites-inherited = Ereditato da { $from }
sites-legacy-warning = Questo sito usa una cifratura obsoleta, non più considerata sicura.

## Sections

sites-section-general = Generale
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Trasferimento
sites-section-sftp = SFTP
sites-section-bookmarks = Segnalibri

## General

sites-field-name = Nome del sito
sites-field-connection-type = Tipo di connessione
sites-conn-ftp = FTP (non cifrato)
sites-conn-ftpes = FTP con TLS esplicito (AUTH TLS)
sites-conn-ftps-implicit = FTP con TLS implicito
sites-conn-sftp = SFTP su SSH
sites-field-address = Indirizzo
sites-field-port = Porta
sites-field-login-type = Tipo di accesso
sites-login-normal = Normale
sites-login-anonymous = Anonimo
sites-login-prompt = Chiedi la password
sites-login-key = Con chiave
sites-field-user = Nome utente
sites-field-password = Password
sites-field-remote-path = Percorso remoto
sites-field-local-path = Percorso locale
sites-field-notes = Note

## FTP

sites-field-list-command = Comando di elenco
sites-list-auto = Rilevamento automatico
sites-field-data-mode = Modalità della connessione dati
sites-data-global = Usa l'impostazione globale
sites-data-passive = Passiva (PASV)
sites-data-active = Attiva (PORT)

## TLS

sites-field-secure-listing = Elenco dei file cifrato
sites-field-secure-transfers = Trasferimenti di file cifrati
sites-field-secure-fxp = Trasferimenti da sito a sito cifrati

## Transfer

sites-field-fxp-method = Metodo da sito a sito
sites-fxp-direct = Diretto (FXP)
sites-fxp-indirect = Indiretto (attraverso questo computer)
sites-field-fxp-source-active = Come origine, usa la modalità attiva (PORT)
sites-field-fxp-target-passive = Come destinazione, usa la modalità passiva (PASV)

## Site Manager con i siti salvati, e il vault

sites-conn-ftpes-ssl = FTP con TLS esplicito (AUTH SSL)
sites-login-agent = Chiave custodita da un agente SSH
sites-field-addresses-hint = Uno per riga: host oppure host:porta
sites-field-account = Account
sites-section-connection = Connessione
sites-global = Globale ({ $value })
sites-custom = Personalizzato
choice-yes = Sì
choice-no = No
sites-field-list-parameters = Parametri del listato
sites-list-params-default = Nessuno
sites-list-params-hidden = Mostra i file nascosti (-al)
sites-list-params-custom = Parametri personalizzati
sites-field-passive-address = Indirizzo in modalità passiva
sites-passive-auto = Rilevamento automatico
sites-passive-site = Sempre l'indirizzo del sito
sites-passive-announced = Come lo annuncia il server
sites-field-appe = Usa APPE per riprendere gli upload
sites-field-use-feat = Chiedi al server le sue funzioni (FEAT)
sites-field-pret = Invia PRET prima dei trasferimenti
sites-pret-auto = Quando il server lo richiede
sites-pret-always = Sempre
sites-pret-never = Mai
sites-field-allow-clear-fxp = Consenti il sito-a-sito in chiaro quando cifrare è impossibile
sites-field-check-data-cert = Controlla il certificato delle connessioni dati
sites-field-tls-min = Versione minima di TLS
sites-field-certificates = Certificato del server
sites-certificates-count = { $count } accettati
sites-certificates-reset = Dimentica
sites-field-host-keys = Chiave host
sites-field-private-key = Chiave privata
sites-field-connect-timeout = Tempo massimo di connessione (secondi)
sites-field-retry-delay = Attesa tra i tentativi (secondi)
sites-field-retry-count = Numero di tentativi
sites-field-bind-address = Indirizzo IP locale da usare
sites-delete = Elimina
sites-delete-confirm = Eliminare davvero?
sites-duplicate = Duplica
sites-none-selected = Seleziona un sito, oppure creane uno.
sites-saved = Salvato.
sites-unsaved = Salvare le modifiche a { $name }?
action-discard = Scarta
sites-group-note = Gruppo: le sue opzioni valgono per i siti al suo interno
sites-group-rename = Nome del gruppo
sites-error-name = Serve un nome.
sites-error-address = Al sito serve un indirizzo, come host oppure host:porta.
sites-error-port = La porta deve essere un numero tra 1 e 65535.
sites-error-duplicate = Quel nome è già usato in quel punto.
sites-error-storage = Salvataggio non riuscito: { $reason }
sites-password-locked = Sblocca il vault per vedere o salvare la password
sites-password-no-vault = Crea il vault per salvare una password
vault-create-title = Crea il vault
vault-unlock-title = Sblocca il vault
vault-explain = Le password sono conservate cifrate sotto un'unica master password. Se viene dimenticata non si possono recuperare.
vault-master-password = Master password
vault-repeat = Ripetila
vault-create = Crea
vault-unlock = Sblocca
vault-mismatch = Le due password sono diverse.
vault-empty = La master password non può essere vuota.
vault-wrong = Master password errata.
password-title = Password richiesta
password-question = Password per { $site }
vault-remember = Ricordala nel portachiavi di sistema
