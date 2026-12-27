# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · **Deutsch** · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Dein DNS-Eintrag bei Cloudflare zeigt auch dann auf die richtige öffentliche IP-Adresse, wenn dein Internetanbieter sie ändert.** ElgDDNS ist ein schlanker, in Rust geschriebener Client für dynamisches DNS (DDNS). Er läuft auf einem Rechner, NAS oder Router in deinem Netzwerk. Wenn du Hintergrundaktualisierungen aktivierst, prüft ElgDDNS die IP standardmäßig jede Minute, auch bei geschlossenem Terminal. DNS-Einträge ändert es nur bei Bedarf.

[Release herunterladen](https://github.com/ELGLabs/elgddns/releases) · [Dynamische, statische oder Lite-Version auswählen (Englisch)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Über die Befehlszeile einrichten oder synchronisieren
./elgddns tui   # Das interaktive Ratatui-Dashboard öffnen
```

![Eingabe des Hostnamens in ElgDDNS in einem 112×32 großen Terminal mit einer animierten Verbindung zwischen den beiden Logos](docs/tui.gif)

## Aus dem Quellcode bauen

Du brauchst eine stabile Rust-Version und einen C-Compiler. Das Projekt wurde unter Linux mit Rust 1.95 getestet. Installiere unter Debian oder Ubuntu `build-essential`, `pkg-config` und `cmake`. Wenn du die libcurl des Systems verwendest, brauchst du zusätzlich `libcurl4-openssl-dev` und `ca-certificates`. Installiere unter macOS die Xcode Command Line Tools.

Führe die folgenden Befehle im Stammverzeichnis des Repositorys aus. Wenn du einen Zeitplan einrichten möchtest, verschiebe die ausführbare Datei vor dem ersten Start an ihren endgültigen Speicherort.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Unter Windows startest du das Programm nach dem Kompilieren mit `.\target\release\elgddns.exe tui` im Stammverzeichnis des Repositorys. Für eine kleinere Version mit Befehlszeile und Hintergrundaktualisierungen verwende `cargo build --locked --release --no-default-features`.

[Plattformen, OpenWrt und Docker (Englisch)](docs/en/platforms.md)

## Mit Cloudflare verbinden

1. Wähle in einer aktiven Cloudflare-Zone einen eigenen Hostnamen für DDNS, etwa `home.example.com`. Gib internationalisierte Domainnamen im Punycode-Format ein.
2. Erstelle ein eigenes [Cloudflare-API-Token](https://dash.cloudflare.com/profile/api-tokens) für dieses Gerät. Erteile die Berechtigungen **Zone Read** und **DNS Write** (in manchen Ansichten **DNS Edit**). Beschränke den Zugriff auf die benötigte Zone. Verwende keinen Global API Key.
3. Führe einen der beiden Befehle am Seitenanfang aus. Gib den Hostnamen ein und füge das Token in das verdeckte Eingabefeld ein. ElgDDNS ermittelt die IDs der Zone und der Einträge automatisch.
4. Prüfe die erkannten IP-Adressen und die vorgeschlagenen DNS-Änderungen. Drücke `Y` nur, wenn Gerät, Hostname und Eintragstypen stimmen. Ist kein Schlüsselspeicher verfügbar, wähle eine eigene Passphrase mit mindestens 12 Zeichen, um das Token zu verschlüsseln.
5. Damit die Synchronisierung nach dem Schließen des Terminals weiterläuft, antworte auf **Enable background updates?** mit `Y`. Drücke `Enter` für das Standardintervall von 1 Minute oder gib eine ganze Zahl zwischen **1 und 1440** Minuten ein, etwa `7` oder `90`. Warte vor dem Beenden auf **You can close the terminal**.

**Jedes Profil verwaltet einen Hostnamen** mit höchstens einem A- und einem AAAA-Eintrag. Mit `E` kannst du im Dashboard den Hostnamen ändern oder das Token ersetzen. Bei einem Wechsel verwaltet ElgDDNS den alten Hostnamen nicht mehr. Seine Einträge bei Cloudflare bleiben erhalten.

## Hintergrundaktualisierungen ändern oder beenden

Öffne `./elgddns tui` und drücke erst `S` (Settings) → `Enter` (Timer), dann `Y`. Gib ein neues Intervall ein, behalte mit `Enter` den angezeigten Wert bei oder gib `0` ein und bestätige, um die Aktualisierungen zu beenden. Auch die interaktive Befehlszeile fragt nach der Synchronisierung nach dem Zeitplan. Mit `N` bleiben die Einstellungen unverändert. In einem nicht interaktiven Skript synchronisiert die CLI standardmäßig nur einmal.

**Prüfe vor dem Abmelden oder Neustarten die Zeile `Timer`.** Bei benutzergebundenen Aufgaben musst du dich eventuell erneut anmelden. Steht dort `Background / … min`, starte den Hintergrundprozess nach einem Neustart erneut. Für Server im Dauerbetrieb findest du hier die englischen Anleitungen zum [Start beim Hochfahren](docs/en/services.md) und zur [Zeitplanung je Betriebssystem](docs/en/operations.md#background-updates).

## Dashboard bedienen

Drücke `S` für **Settings**. Wähle mit `↑` / `↓` oder `Tab` eine Zeile aus und öffne oder ändere sie mit `Enter`. Du kannst auch direkt auf die Zeile klicken. Mit `Esc` gehst du zurück. Anzeige- und Mauseinstellungen gelten für die aktuelle Sitzung. In der Übersicht schließt **Q Close UI** das Dashboard, ohne den Zeitplan zu ändern.

Wenn dein Terminal die Maus unterstützt, kannst du Schaltflächen anklicken. Ziehst du den Mauszeiger bei gedrückter Taste darüber, wird der Klick abgebrochen. Zum Kopieren drückst du `F2`, markierst den Text wie gewohnt und drückst erneut `F2`, um zur Maussteuerung zurückzukehren. Manche Terminals unterstützen auch die Textauswahl bei gedrückter `Shift`-Taste.

| Taste | Funktion |
| --- | --- |
| `F2` | Zwischen Maussteuerung und Textauswahl wechseln |
| `F3` | Animation anhalten oder fortsetzen |
| `F4` | Bei Darstellungsfehlern zwischen feinen Pixeln und ASCII-Blöcken wechseln |
| `↑` / `↓` oder Mausrad | Scrollen, wenn der Inhalt nicht ins Fenster passt |
| `U` | DNS sofort prüfen, auch wenn die IP im Cache steht |
| `E` | Einstellungen bearbeiten und Änderungen prüfen |
| `S` | `Settings` für Zeitplan, Hostnamen, Token, Anzeige und Maus öffnen |
| `T` | Hintergrundaktualisierungen aktivieren, ändern oder beenden |
| `F` | In der Übersicht zwischen Farbe und Schwarz-Weiß wechseln |
| `Q` / `Esc` | Dashboard schließen oder aktuelle Aktion abbrechen |

**Fenstergröße.** Ein farbfähiges UTF-8-Terminal mit 80×24 Zeichen zeigt beide Logos und eine fette Überschrift. Ab 92 Spalten erscheint bei ausreichender Höhe ein großer ElgDDNS-Schriftzug. In kleineren Fenstern bleibt der Titel einzeilig, damit das Formular Platz hat. Die Mindestgröße beträgt 40×14 Zeichen. Vergrößere das Fenster, wenn du vor dem Bestätigen nicht alle DNS-Änderungen sehen kannst.

**Darstellung und Animation.** ElgDDNS erkennt den Terminaltyp sowie die Unterstützung für Farben und UTF-8. Es kann nicht jedes Zeichen deiner Schriftart prüfen. Drücke `F4`, wenn du Kästchen oder unterbrochene Linien siehst. Mit `NO_MOTION=1` startest du ohne Animation, mit `NO_COLOR=1` ohne Farbe. Bei `TERM=dumb` verwendet das Programm einfache Texteingaben.

Die Animation läuft mit höchstens 8 Bildern pro Sekunde, über SSH mit 4 und auf MIPS mit 2,5. Sie pausiert während der Textauswahl und wenn das Terminal einen Fokusverlust meldet. Die CLI und geplante Prüfungen zeichnen kein Dashboard.

## Was ändert sich im DNS?

- **Bestehende Einträge.** ElgDDNS ändert per [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) nur die IP. TTL und Proxy-Einstellungen bleiben erhalten. Bei der Einrichtung übernimmt es nur bereits vorhandene Adressfamilien, die das Gerät erkennen kann.
- **Neue Hostnamen.** Je nach Verbindung schlägt ElgDDNS einen A-Eintrag, einen AAAA-Eintrag oder beides vor. **Neue Einträge verwenden DNS only und machen die öffentliche IP sichtbar.** Die TTL steht auf Auto.
- **Konflikte.** Ein CNAME, mehrere Einträge desselben Typs oder eine geänderte Eintrags-ID verhindern die betroffene Aktualisierung. Wenn eine Adressfamilie die Verbindung verliert, kann die andere weiter synchronisieren. ElgDDNS löscht keine Einträge.
- **Unveränderte IP.** Jede fällige Prüfung fragt das DNS bei Cloudflare ab. Eine Anfrage genügt für A und AAAA. Nur abweichende Einträge werden geändert. **Last auto sync** zeigt die letzte erfolgreiche automatische Synchronisierung an, **DNS verified** die letzte erfolgreiche Prüfung des jeweiligen Eintrags.
- **IP-Erkennung.** Unter OpenWrt bevorzugt ElgDDNS die öffentliche IPv4-Adresse am WAN, sofern es genau eine gibt. Andernfalls nutzt es den Diagnosedienst [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) über HTTPS. Lässt sich keine gültige IP ermitteln, bleiben die DNS-Einträge der jeweiligen Adressfamilie unverändert.

DDNS öffnet keine Router-Ports und umgeht kein CGNAT. Prüfe bei einem VPN oder mehreren Internetanschlüssen die erkannte IP vor dem Bestätigen.

## Lokale Daten und Sicherheit

ElgDDNS speichert seine Dateien in `~/.elglabs/elgddns/`. Die verschlüsselte Datei `vault.bin` enthält das Token und die Konfiguration. `state.json` speichert IP-Adressen, Eintrags-IDs und Prüfzeitpunkte zwischen. `schedule.json` enthält den Zeitplan. Sperrdateien verhindern gleichzeitige Aktualisierungen. Das Token wird ausschließlich über HTTPS an `api.cloudflare.com` gesendet. ELGLabs betreibt keinen Vermittlungsserver.

Die [Anleitung zum Schutz des Tresors, zum Tokenwechsel und zum Entfernen des Zeitplans](docs/en/operations.md) ist auf Englisch verfügbar. Falls das Token in fremde Hände geraten sein könnte, [ersetze es sofort bei Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## Lizenz

ElgDDNS steht unter der [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Wenn du eine geänderte Version weitergibst, die unter die GPL fällt, behalte die Lizenz bei und stelle den zugehörigen Quellcode gemäß den Lizenzbedingungen bereit. Die [GNU-FAQ](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) erläutert die private Nutzung und die Weitergabe.
