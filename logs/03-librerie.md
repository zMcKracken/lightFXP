# 03 — Librerie

Versioni lette da crates.io il 2026-11-29 con `cargo search` e con l'API di crates.io. Toolchain presente sulla macchina: Rust 1.100.0, Docker 29.9.2, Compose 5.6.1.

Regola: al momento dello scaffold le versioni si fissano con `cargo add` (ultima stabile), `Cargo.lock` va nel repository, e ogni aggiornamento deve superare `cargo xtask check`. Le versioni qui sotto servono a sapere a che punto è l'ecosistema, non sono vincoli.

## Runtime e rete

| Crate | Versione | Uso | Note |
|-------|----------|-----|------|
| `tokio` | 1.54.1 | Runtime asincrono, socket, timer | Runtime multi-thread in un thread separato dalla GUI. |
| `tokio-util` | 0.7.20 | Codec di linea per il canale di controllo, `CancellationToken` | |
| `bytes` | 1.12.2 | Buffer | |
| `socket2` | 0.6.5 | Opzioni socket: bind su interfaccia e su intervallo di porte (modalità attiva), keepalive, buffer | |
| `tokio-socks` | 0.5.3 | Proxy SOCKS4, SOCKS4a, SOCKS5 | `fast-socks5` 1.0.0 è l'alternativa ma copre solo SOCKS5. |
| `hickory-resolver` | 0.26.4 | DNS (facoltativo) | Di default si usa il resolver di sistema; hickory solo se servono round-robin esplicito o DNS-over-TLS. |

Il proxy HTTP CONNECT e le varianti di proxy FTP (`USER utente@host`, `SITE host`, `OPEN host`, script personalizzato) si scrivono in casa: sono poche righe di protocollo e nessuna libreria le copre tutte.

## TLS

| Crate | Versione | Uso | Note |
|-------|----------|-----|------|
| `rustls` | 0.23.46 (stabile) | Backend TLS di default, TLS 1.2 e 1.3 | Esiste una 0.24.0-dev.3: non si usa finché non è stabile. |
| `tokio-rustls` | 0.26.6 | Stream TLS asincroni | Dipende da `rustls ^0.23.27`. |
| `aws-lc-rs` | 1.19.0 | Provider crittografico di rustls | Licenza verificata: `aws-lc-sys` 0.47.0 non contiene più la vecchia licenza OpenSSL, quindi è compatibile con GPLv3. Alternativa: `ring` 0.17.14 (Apache-2.0 AND ISC). |
| `rustls-platform-verifier` | 0.7.1 | Verifica dei certificati con lo store del sistema operativo | Affiancato da un trust store proprio per i certificati self-signed accettati dall'utente (tipici di glftpd). |
| `openssl` | 0.10.82 | Backend legacy opzionale (feature `legacy-tls`) | Vedi rischio sotto. |
| `tokio-openssl` | 0.6.5 | Stream asincroni per il backend legacy | |

Rischio da verificare prima di scrivere il backend legacy: `openssl-src` è arrivato alla serie 400 (OpenSSL 4.0.3). Va controllato se OpenSSL 4 compila ancora TLS 1.0/1.1 e i cifrari vecchi; se no, il backend legacy deve fissare `openssl-src` alla serie 3.x. In ogni caso serve il livello di sicurezza 0 (`@SECLEVEL=0`) impostato solo sulla connessione del sito legacy.

## SSH e SFTP

| Crate | Versione | Uso | Note |
|-------|----------|-----|------|
| `russh` | 0.65.4 | Client SSH in puro Rust | Backend crittografico `aws-lc-rs` (lo stesso di rustls). Include agent SSH e Pageant su Windows. Il vecchio crate `russh-keys` è confluito qui e non va usato. |
| `russh-sftp` | 4.0.0 | Sottosistema SFTP | |
| `ssh-key` | via russh | Formati delle chiavi (OpenSSH, cifrate) | russh fissa `=0.7.0-rc.12`: non aggiungerlo come dipendenza diretta con un'altra versione. Per le chiavi PuTTY `.ppk` va verificato il supporto in russh al momento dell'implementazione. |

## Interfaccia

| Crate | Versione | Uso | Note |
|-------|----------|-----|------|
| `eframe` / `egui` | 0.37.0 | Finestra e widget | |
| `egui_extras` | 0.37.0 | `TableBuilder`: tabelle virtualizzate con colonne ridimensionabili per i pannelli file e la coda | |
| `egui_tiles` | 0.18.0 | Disposizione dei pannelli (affianca, impila, ridimensiona, trascina) | Alternativa: `egui_dock` 0.22.0. Si sceglie nella fase GUI con un prototipo. |
| `egui_kittest` | 0.37.0 | Test dell'interfaccia via AccessKit e snapshot | |
| `rfd` | 0.18.0 | Dialoghi nativi apri/salva | |
| `arboard` | 3.7.0 | Appunti (anche per il monitor degli appunti di FlashFXP) | |
| `open` | 5.4.5 | Aprire file e URL con il programma di sistema | |
| `trash` | 5.4.0 | Cestino per le cancellazioni locali | |
| `notify` | 9.0.0 | Aggiornamento automatico del pannello locale; rilevare il salvataggio di un file remoto aperto in un editor esterno | |

Font: i font predefiniti di egui coprono latino e cirillico. I nomi di file in altre scritture (CJK, arabo) richiedono il caricamento dei font di sistema come fallback, da prevedere nella fase GUI.

## Lingue

| Crate | Versione | Uso |
|-------|----------|-----|
| `fluent-bundle` | 0.16.0 | Motore Fluent (plurali, genere, argomenti) |
| `fluent-templates` | 0.15.1 | Caricamento dei file `.ftl` incorporati nel binario, con fallback all'inglese |
| `unic-langid` | 0.9.6 | Identificatori di lingua |

`cargo xtask i18n-check` fallisce se una chiave esiste in inglese ma manca in una delle altre cinque lingue, o viceversa.

## Configurazione, segreti, dati

| Crate | Versione | Uso | Note |
|-------|----------|-----|------|
| `serde` | 1.0.229 | Serializzazione | |
| `toml` | 1.2.3 | File di impostazioni e siti | |
| `redb` | 5.0.0 | Database embedded in puro Rust: coda, statistiche, cache dei listati, chiavi host, certificati accettati | Alternativa: `rusqlite` 0.43.0 (SQLite, codice C). |
| `directories` | 6.0.0 | Percorsi standard per OS; ignorati in modalità portabile | |
| `argon2` | 0.6.0 | Derivazione della chiave del vault dalla master password (Argon2id) | |
| `chacha20poly1305` | 0.11.0 | Cifratura autenticata del vault (XChaCha20-Poly1305) | |
| `secrecy` + `zeroize` | 0.10.3 / 1.9.2 | Segreti in memoria azzerati al rilascio e mai stampati nei log | |
| `keyring` | 4.2.0 | Portachiavi di sistema per lo sblocco automatico del vault | |

`age` 0.12.1 è stato scartato come formato del vault perché la libreria si dichiara ancora beta.

## Protocollo, file, utilità

| Crate | Versione | Uso |
|-------|----------|-----|
| `encoding_rs` | 0.8.44 | Nomi di file non UTF-8 (CP1251, CP1252, ISO-8859-x, Shift-JIS…) |
| `jiff` | 1.0.3 | Date, fusi orari dei server, pianificatore |
| `globset` / `regex` | 0.4.22 / 1.13.2 | Skiplist, filtri, lista di priorità, evidenziazione dei file |
| `flate2` | 1.1.11 | MODE Z |
| `crc32fast`, `md-5`, `sha1`, `sha2` | 1.5.6 / 0.11.0 / 0.11.0 / 0.11.2 | SFV, XCRC, XMD5, XSHA, HASH |
| `tracing` | 0.1.44 | Log interni (distinti dalla finestra di stato, che mostra il dialogo FTP) |
| `thiserror` / `anyhow` | 2.0.21 / 1.0.105 | Errori: `thiserror` nelle librerie, `anyhow` solo in CLI e GUI |
| `clap` | 4.6.10 | CLI |

## Solo per l'import da FlashFXP

| Crate | Versione | Uso |
|-------|----------|-----|
| `rust-ini` | 0.21.3 | `flashfxp.ini` |
| `quick-xml` | 0.42.0 | Export XML dei siti, se il formato risulta XML |

Le password di `Sites.dat` sono offuscate con uno XOR a chiave fissa: per leggerle non serve nessuna libreria crittografica. I cifrari a blocchi (`aes` 0.9.4, `blowfish` 0.10.0, `des` 0.9.0, `cbc` 0.2.1) servirebbero solo per leggere i file protetti dalla "Application Password Protection", il cui algoritmo non è documentato: per ora quel caso è fuori ambito (vedi 07) e nessuno di questi crate entra nel workspace.

## Test

| Crate / strumento | Versione | Uso |
|-------------------|----------|-----|
| `libunftp` + `unftp-sbe-fs` | 0.25.1 / 0.4.1 | Server FTP/FTPS in Rust avviato dentro il processo di test: test d'integrazione rapidi senza Docker |
| `testcontainers` | 0.28.0 | Avvio dei container del laboratorio dai test |
| `insta` | 1.49.0 | Snapshot dei parser (listati, risposte, FEAT) |
| `proptest` | 1.12.0 | Test a proprietà sui parser |
| `cargo-fuzz` | — | Fuzzing dei parser: tutto ciò che arriva dal server è input ostile |
| `cargo-nextest` | 0.9.152 | Esecuzione dei test |

## Sicurezza della catena di fornitura e rilascio

| Strumento | Versione | Uso |
|-----------|----------|-----|
| `cargo-deny` | 0.22.2 | Licenze compatibili con GPLv3, avvisi di sicurezza, crate vietati, duplicati |
| `cargo-audit` | 0.23.0 | Database RustSec |
| `cargo-auditable` | 0.7.8 | Elenco delle dipendenze incorporato nel binario |
| `cargo-vet` | 0.10.3 | Revisione delle dipendenze (facoltativo, da valutare a progetto avviato) |
| `cargo-about` | 0.9.3 | File delle licenze di terze parti da allegare ai binari |
| `cargo-dist` | 0.34.0 | Build di rilascio e installer |
| `axoupdater` | 0.10.3 | Aggiornamento automatico abbinato a cargo-dist |

## Licenze verificate

Lette dall'API di crates.io il 2026-11-29. Tutte compatibili con GPL-3.0-or-later.

| Crate | Licenza |
|-------|---------|
| `rustls` 0.23.46 | Apache-2.0 OR ISC OR MIT |
| `aws-lc-rs` 1.19.0 | ISC AND (Apache-2.0 OR ISC) |
| `aws-lc-sys` 0.47.0 | ISC, Apache-2.0, MIT, BSD-3-Clause, MIT-0 (combinazioni) |
| `russh` 0.65.4, `russh-sftp` 4.0.0 | Apache-2.0 |
| `eframe` 0.37.0, `egui_tiles` 0.18.0 | MIT OR Apache-2.0 |
| `openssl` 0.10.82 | Apache-2.0 |
| `redb` 5.0.0, `keyring` 4.2.0 | MIT OR Apache-2.0 |
| `libunftp` 0.25.1 | Apache-2.0 |
| `fluent-bundle` 0.16.0 | Apache-2.0 OR MIT |
| `tokio-socks` 0.5.3 | MIT |

Apache-2.0 è compatibile con GPLv3 ma non con GPLv2: per questo la licenza del progetto è "3.0 o successive" e non può scendere alla 2.
