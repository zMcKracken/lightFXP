# Piano di LightFXP

LightFXP è una riscrittura in Rust del client FTP/FXP FlashFXP, per Windows, macOS e Linux. Questa cartella contiene il piano: cosa si costruisce, come, in che ordine, e cosa resta da decidere.

Chi riprende il lavoro dopo una pausa legge, nell'ordine: lo stato in cima a [06](06-roadmap.md), le decisioni in [01](01-decisioni.md), le domande aperte in [08](08-domande-aperte.md).

## Documenti

| File | Contenuto |
|------|-----------|
| [01-decisioni.md](01-decisioni.md) | Le decisioni prese dall'utente e le scelte tecniche modificabili. Fa testo su tutto il resto |
| [02-architettura.md](02-architettura.md) | I crate del workspace, la sessione FTP, l'orchestratore FXP, il vault, l'interfaccia, i test |
| [03-librerie.md](03-librerie.md) | Le librerie scelte, con versioni e licenze verificate |
| [04-inventario-opzioni-flashfxp.md](04-inventario-opzioni-flashfxp.md) | Ogni opzione e funzione di FlashFXP da replicare, con il grado di affidabilità di ogni voce (in inglese) |
| [05-laboratorio-docker.md](05-laboratorio-docker.md) | I server FTP di prova, cosa hanno insegnato e la matrice FXP osservata |
| [06-roadmap.md](06-roadmap.md) | Le 14 fasi con il criterio di completamento di ciascuna, e lo stato attuale |
| [07-import-flashfxp.md](07-import-flashfxp.md) | Come si importano siti, password, code e comandi da un'installazione FlashFXP |
| [08-domande-aperte.md](08-domande-aperte.md) | Decisioni ancora da prendere, scelte tecniche rinviate, rischi |
| [09-piano-di-test.md](09-piano-di-test.md) | Come si provano tutte le opzioni e le loro combinazioni, e come si misura la copertura |
| [screenshots/](screenshots/) | Immagini del prototipo dell'interfaccia |

Fuori da questa cartella: [`lab/NOTES.md`](../lab/NOTES.md) contiene le note complete della ricerca sui server (in inglese), [`lab/README.md`](../lab/README.md) le istruzioni del laboratorio.

## Comandi

```sh
cargo xtask check                 # tutti i controlli da superare prima di un commit
cargo xtask lab up gl1 gl2        # avvia i server di prova indicati
cargo xtask lab smoke             # prova login, upload, download e listato
cargo xtask lab down              # spegne il laboratorio
cargo run -p lightfxp-gui         # apre il prototipo dell'interfaccia con dati finti
cargo test -p lightfxp-gui --test screenshots -- --ignored   # rigenera le immagini
```

## Lingue

Questo piano è in italiano. Codice, commenti, messaggi di commit e documentazione del repository sono in inglese. L'inventario delle opzioni e le note del laboratorio sono in inglese perché riportano etichette e risposte dei server così come sono.
