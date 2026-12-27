# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · **Italiano** · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Mantieni il record DNS di Cloudflare puntato al tuo IP pubblico anche quando il provider cambia l’indirizzo.** ElgDDNS è un client leggero per il DNS dinamico (DDNS) scritto in Rust. Puoi eseguirlo su un computer, un NAS o un router della tua rete. Se attivi gli aggiornamenti in background, per impostazione predefinita controlla l’IP ogni minuto, anche dopo la chiusura del terminale. Modifica i record DNS solo quando serve.

[Scarica una versione](https://github.com/ELGLabs/ElgDDNS/releases) · [Scegli tra le versioni dinamica, statica e Lite (in inglese)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Configurare o sincronizzare dalla riga di comando
./elgddns tui   # Aprire il pannello interattivo di Ratatui
```

![Inserimento del nome host in ElgDDNS in un terminale 112×32 con una linea animata tra i due loghi](docs/tui.gif)

## Compilare dai sorgenti

Servono la versione stabile di Rust e un compilatore C. Il progetto è stato testato con Rust 1.95 su Linux. Su Debian o Ubuntu installa `build-essential`, `pkg-config` e `cmake`. Se usi la libreria libcurl di sistema, installa anche `libcurl4-openssl-dev` e `ca-certificates`. Su macOS installa gli Xcode Command Line Tools.

Esegui questi comandi dalla directory principale del repository. Se intendi pianificare gli aggiornamenti, sposta l’eseguibile nella posizione definitiva prima del primo avvio.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Su Windows, dopo la compilazione, esegui `.\target\release\elgddns.exe tui` dalla directory principale del repository. Per una versione più piccola con la sola CLI e il supporto agli aggiornamenti in background, usa `cargo build --locked --release --no-default-features`.

[Piattaforme, OpenWrt e Docker (in inglese)](docs/en/platforms.md)

## Collegarsi a Cloudflare

1. Scegli un nome host riservato al DDNS, ad esempio `home.example.com`, in una zona attiva su Cloudflare. Inserisci i nomi di dominio internazionalizzati in formato Punycode.
2. Crea un [token API di Cloudflare](https://dash.cloudflare.com/profile/api-tokens) dedicato a questo dispositivo. Concedi i permessi **Zone Read** e **DNS Write** (**DNS Edit** in alcune interfacce). Limita l’accesso alle zone da aggiornare. Non usare la Global API Key.
3. Esegui uno dei comandi indicati sopra. Inserisci un nome o più nomi separati da virgole, ad esempio `example.com, home.example.com, nas.example.net`. Incolla il token nel campo nascosto. ElgDDNS recupera gli ID della zona e dei record per ogni nome.
4. Controlla gli indirizzi IP rilevati e le modifiche DNS proposte. Premi `Y` solo se il dispositivo, il nome host e i tipi di record sono corretti. Se il sistema non dispone di un archivio di chiavi, scegli una passphrase esclusiva di almeno 12 caratteri per cifrare il token.
5. Per proseguire la sincronizzazione dopo aver chiuso il terminale, rispondi `Y` alla domanda **Enable background updates?** Premi `Enter` per usare l’intervallo predefinito di 1 minuto oppure inserisci un numero intero da **1 a 1440** minuti, ad esempio `7` o `90`. Prima di uscire attendi il messaggio **You can close the terminal**.

**Fino a 16 domini e sottodomini** possono condividere l’IP pubblico del dispositivo e la stessa pianificazione. Ogni nome ammette al massimo un record A e un AAAA. Controlla ogni nome. Solo l’ultima conferma applica le modifiche al DNS. Se usi token diversi, aggiungi i nomi in gruppi separati.

Premi `E` nel pannello per aprire **Settings → Hostnames & tokens** oppure usa il menu della CLI dopo la sincronizzazione. Premi `A` per aggiungere nomi, `E` per modificare un nome o il token e `R` per interrompere la gestione locale di un nome. I record rimangono su Cloudflare. Premi `Enter` nel campo del token per riutilizzare quello del nome mostrato.

**Usi `v0.0.1`?** Prima di aggiungere il secondo nome, aggiorna l’eseguibile dell’attività pianificata e riavvia i processi o i servizi della vecchia versione. La nuova versione apre automaticamente l’archivio esistente. Le versioni precedenti non leggono archivi con più nomi.

## Modificare o interrompere gli aggiornamenti in background

Apri `./elgddns tui`, premi `S` (Settings) → `Enter` (Timer) e poi `Y`. Inserisci il nuovo intervallo, premi `Enter` per mantenere il valore visualizzato oppure digita `0` e conferma per interrompere gli aggiornamenti. Nella CLI scegli `T` dopo la sincronizzazione. Scegli `N` per mantenere le impostazioni correnti. In uno script non interattivo, la CLI esegue per impostazione predefinita una sola sincronizzazione.

**Controlla la riga `Timer` prima di disconnetterti o riavviare il sistema.** Le attività associate al tuo account potrebbero richiedere un nuovo accesso. Se appare `Background / … min`, riattiva il processo in background dopo il riavvio. Per i server che devono funzionare in modo continuativo, consulta le guide in inglese sull’[avvio automatico](docs/en/services.md) e sulla [pianificazione per sistema operativo](docs/en/operations.md#background-updates).

## Comandi del pannello

Premi `S` per aprire **Settings**. Spostati con `↑` / `↓` o `Tab` e premi `Enter` per aprire una voce o cambiarne lo stato. Puoi anche fare clic sulla riga. Torna indietro con `Esc`. Le impostazioni dello schermo e del mouse valgono per la sessione corrente. Nella schermata principale, **Q Close UI** chiude il pannello senza modificare la pianificazione.

Se il terminale supporta il mouse, puoi fare clic sui pulsanti. Il trascinamento sopra un pulsante annulla il clic. Per copiare del testo, premi `F2`, seleziona il testo come al solito e premi di nuovo `F2` per ripristinare i comandi del mouse. Alcuni terminali consentono anche di selezionare il testo tenendo premuto `Shift`.

| Tasto | Azione |
| --- | --- |
| `F2` | Passa dai comandi del mouse alla selezione del testo e viceversa |
| `F3` | Mette in pausa o riprende l’animazione |
| `F4` | Alterna pixel dettagliati e blocchi ASCII se i caratteri appaiono errati |
| `↑` / `↓` o rotellina del mouse | Scorre il contenuto che supera i limiti della finestra |
| `U` | Verifica subito tutti i nomi, anche se l’IP è in cache |
| `E` | Apri l’elenco dei nomi host |
| `←` / `→` | Cambia nome nella panoramica |
| `S` | Apri `Settings` per gestire pianificazione, nome host, token, schermo e mouse |
| `T` | Attiva, riprogramma o interrompe gli aggiornamenti in background |
| `F` | Alterna colore e monocromia nella schermata principale |
| `Q` / `Esc` | Chiude il pannello o annulla l’azione corrente |

**Dimensioni della finestra.** Un terminale a colori da 80×24 con supporto UTF-8 mostra entrambi i loghi e il titolo in grassetto. A partire da 92 colonne, se c’è abbastanza spazio in altezza, compare la scritta ElgDDNS in grande. Nelle finestre più piccole il titolo occupa una sola riga per lasciare spazio al modulo. Le dimensioni minime sono 40×14. Se non vedi tutte le modifiche DNS, allarga la finestra prima di confermare.

**Visualizzazione e animazione.** ElgDDNS rileva il tipo di terminale e il supporto per colori e UTF-8. Non può verificare ogni singolo glifo del carattere in uso. Premi `F4` se vedi quadratini o linee interrotte. Imposta `NO_MOTION=1` per avviare senza animazioni o `NO_COLOR=1` per usare la modalità monocromatica. Con `TERM=dumb` il programma usa semplici richieste di testo.

L’animazione è limitata a 8 fotogrammi al secondo, 4 via SSH e 2,5 su MIPS. Si interrompe durante la selezione del testo e quando il terminale segnala di aver perso il focus. La CLI e le verifiche pianificate non visualizzano il pannello.

## Cosa cambia nel DNS?

- **Record esistenti.** ElgDDNS usa [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) per cambiare solo l’IP, mantenendo il TTL e le impostazioni del proxy. Alla prima configurazione prende in gestione solo le famiglie di indirizzi già presenti che il dispositivo riesce a rilevare.
- **Nuovi nomi host.** In base alla connettività, ElgDDNS propone di creare un record A, un AAAA o entrambi. **I nuovi record usano DNS only e rendono visibile l’IP pubblico.** Il TTL è impostato su Auto.
- **Conflitti.** Un CNAME, più record dello stesso tipo o un ID cambiato bloccano l’aggiornamento interessato. Se una famiglia di indirizzi perde la connessione, l’altra può continuare a sincronizzarsi. ElgDDNS non elimina mai i record.
- **IP invariato.** Ogni verifica pianificata consulta il DNS di Cloudflare. Una richiesta per nome copre A e AAAA. Se un nome genera un errore, gli altri continuano a sincronizzarsi. Vengono modificati solo i record che non corrispondono. **Last auto sync** indica l’ultima sincronizzazione automatica riuscita e **DNS verified** l’ultima verifica riuscita per ciascun record.
- **Rilevamento dell’IP.** Su OpenWrt, ElgDDNS preferisce l’indirizzo IPv4 pubblico della WAN se ce n’è uno solo. Negli altri casi interroga il servizio diagnostico [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) tramite HTTPS. Se non ottiene un IP valido, lascia invariati i record di quella famiglia.

Il DDNS non apre porte sul router e non aggira il CGNAT. Se usi una VPN o più connessioni Internet, controlla l’IP rilevato prima di confermare.

## Dati locali e sicurezza

ElgDDNS salva i suoi file in `~/.elglabs/elgddns/`. Il file cifrato `vault.bin` contiene i token e la configurazione. `state.json` conserva nella cache gli IP, gli hash degli identificativi, gli indicatori di errore e gli orari delle verifiche. `schedule.json` contiene la pianificazione. I file di blocco impediscono aggiornamenti simultanei. Il token viene inviato solo a `api.cloudflare.com` tramite HTTPS. ELGLabs non gestisce alcun server intermedio.

Consulta la [guida alla protezione dell’archivio, alla sostituzione del token e alla rimozione delle attività pianificate (in inglese)](docs/en/operations.md). Se sospetti una fuga di dati, [sostituisci subito il token su Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## Licenza

ElgDDNS è distribuito con [licenza GNU GPL versione 3](LICENSE) (`GPL-3.0-only`). Quando distribuisci una versione modificata soggetta alla GPL, conserva la licenza e fornisci il codice sorgente corrispondente secondo i suoi termini. Le [FAQ di GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) spiegano l’uso privato e la ridistribuzione.
