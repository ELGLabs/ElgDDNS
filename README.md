# ElgDDNS

**English** · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Keep a Cloudflare DNS record pointed at your public IP, even when your ISP changes it.** ElgDDNS is a lightweight Dynamic DNS (DDNS) client written in Rust. Run it on a computer, NAS or router on your network. Enable background updates to check the IP every minute by default, even after you close the terminal. ElgDDNS writes to DNS only when a change is needed.

[Download a release](https://github.com/ELGLabs/ElgDDNS/releases) · [Choose a dynamic, static or Lite build](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Set up or sync from the command line
./elgddns tui   # Open the interactive Ratatui dashboard
```

![ElgDDNS hostname entry in a 112×32 terminal with an animated connection between the two logos](docs/tui.gif)

## Build from source

Use stable Rust and a C compiler. The project has been tested with Rust 1.95 on Linux. On Debian or Ubuntu, install `build-essential`, `pkg-config` and `cmake`. Builds that use the system libcurl also need `libcurl4-openssl-dev` and `ca-certificates`. On macOS, install Xcode Command Line Tools.

From the repository root, run the following commands. If you plan to enable a schedule, move the executable to a permanent location before the first run.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

On Windows, run `.\target\release\elgddns.exe tui` from the repository root after building. For a smaller CLI-only build with background updates, use `cargo build --locked --release --no-default-features`.

[Platforms, OpenWrt and Docker](docs/en/platforms.md)

## Connect to Cloudflare

1. Pick a dedicated hostname such as `home.example.com` in an active Cloudflare zone. Enter internationalized domain names in Punycode.
2. Create a separate [Cloudflare API token](https://dash.cloudflare.com/profile/api-tokens) for this device. Grant **Zone Read** and **DNS Write** (**DNS Edit** in some dashboards). Restrict access to the zones these names use. Do not use the Global API Key.
3. Run either command above. Enter one name or a comma-separated list such as `example.com, home.example.com, nas.example.net`. Paste the token into the hidden field. ElgDDNS finds the zone and record IDs for each name.
4. Review the detected IP addresses and proposed DNS changes. Press `Y` only if the device, hostname and record types are correct. If the system has no available key store, choose a unique passphrase of at least 12 characters to encrypt the token.
5. To keep syncing after you close the terminal, press `Y` at **Enable background updates?** Press `Enter` for the default of 1 minute, or enter a whole number from **1 to 1440** minutes, such as `7` or `90`. Wait for **You can close the terminal** before exiting.

**Up to 16 domains and subdomains** can share this device’s public IP and one timer. Each name can have one A and one AAAA record. Review each name. Only the final confirmation applies the batch. To use different tokens, add each group separately.

Open **Settings → Hostnames & tokens** with `E` on the dashboard, or use the CLI menu after a sync. Choose `A` to add, `E` to edit a name or token and `R` to stop managing a name locally. Cloudflare keeps its records. At the token prompt, `Enter` reuses the token for the displayed name.

**Upgrading from `v0.0.1`?** Update the scheduled executable and restart any old worker or service before adding a second name. Your single-name vault opens automatically. Older builds cannot read a multi-name vault.

## Change or stop background updates

Open `./elgddns tui`, press `S` (Settings) → `Enter` (Timer), then `Y`. Enter a new interval, press `Enter` to keep the displayed value, or type `0` and confirm to stop. In the CLI, choose `T` after a sync. Choose `N` to leave the current settings unchanged. In a non-interactive script, the CLI syncs once by default.

**Check the `Timer` line before logging out or rebooting.** A user schedule may require you to sign in again. If you see `Background / … min`, restart the worker after a reboot. For an always-on server, see [running at boot](docs/en/services.md) and [scheduling by operating system](docs/en/operations.md#background-updates).

## Dashboard controls

Press `S` for **Settings**. Move with `↑` / `↓` or `Tab` and press `Enter` to open or toggle an item. You can also click a row. `Esc` goes back. Display and mouse changes last for this session. On the overview, **Q Close UI** leaves the existing timer unchanged.

Click buttons in terminals that support mouse input. Dragging across a button cancels the click. To copy text, press `F2`, select text as usual, then press `F2` again to restore mouse control. Some terminals also support selecting text while holding `Shift`.

| Key | Action |
| --- | --- |
| `F2` | Switch between mouse controls and text selection |
| `F3` | Pause or resume animation |
| `F4` | Switch between detailed pixels and ASCII blocks if characters look wrong |
| `↑` / `↓` or mouse wheel | Scroll when content overflows |
| `U` | Check every name now, even with a cached IP |
| `E` | Open the hostname list |
| `←` / `→` | Switch names on the overview |
| `S` | Open `Settings` for the timer, hostname, API token, display and mouse |
| `T` | Enable, reschedule or stop background updates |
| `F` | Toggle color on the overview screen |
| `Q` / `Esc` | Quit the dashboard or cancel the current action |

**Window size.** An 80×24 color terminal with UTF-8 shows both logos and a bold title. At 92 columns or more, a large ElgDDNS banner appears if there is enough height. Smaller windows use a one-line title to make room for the form. The minimum size is 40×14. Enlarge the window if you cannot see all DNS changes before confirming.

**Display and motion.** ElgDDNS detects terminal type, color support and UTF-8. It cannot check every glyph in your font. Press `F4` if you see boxes or broken lines. Set `NO_MOTION=1` to start without animation or `NO_COLOR=1` for monochrome. With `TERM=dumb`, the app uses plain text prompts.

Animation is capped at 8 frames per second, 4 over SSH and 2.5 on MIPS. It pauses during text selection and when the terminal reports loss of focus. The CLI and scheduled checks do not draw the dashboard.

## What changes in DNS?

- **Existing records.** ElgDDNS uses [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) to change only the IP, preserving TTL and proxy settings. Initial setup picks up only existing address families that the device can detect.
- **New hostnames.** Depending on connectivity, ElgDDNS proposes an A record, an AAAA record or both. **New records use DNS only and expose the public IP.** TTL is set to Auto.
- **Conflicts.** A CNAME, duplicate records of the same type or a changed record ID blocks the affected update. If one IP family loses connectivity, the other can still sync. ElgDDNS never deletes records.
- **Stable IP.** Every scheduled check reads Cloudflare DNS, even when your IP stays the same. Each name uses one DNS lookup for A and AAAA. A failure on one name does not block the others. The client sends a change only if a record differs. **Last auto sync** shows the last successful background run. **DNS verified** shows the last successful check for each record.
- **IP detection.** On OpenWrt, ElgDDNS prefers a single public WAN IPv4 address when available. Otherwise it uses the [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) diagnostic endpoint over HTTPS. If detection fails, DNS stays unchanged for that address family.

DDNS does not open router ports or bypass CGNAT. If you use a VPN or multiple uplinks, check the detected IP before confirming.

## Local data and security

ElgDDNS stores its files in `~/.elglabs/elgddns/`. The encrypted `vault.bin` holds the tokens and configuration. `state.json` caches IPs, hashed record identifiers, failure flags and verification times. `schedule.json` stores the schedule. Lock files prevent concurrent updates. The token goes only to `api.cloudflare.com` over HTTPS. ELGLabs runs no intermediary server.

See [vault protection, token replacement and schedule removal](docs/en/operations.md). If you suspect a leak, [rotate the token in Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) immediately.

## License

ElgDDNS is licensed under the [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). When distributing a modified version covered by the GPL, keep the license and provide the corresponding source as required by its terms. The [GNU FAQ](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) explains private use and redistribution.
