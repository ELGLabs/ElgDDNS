# Operations and security

[English README](../../README.md) · [Tiếng Việt](../operations.md)

## Where is the token stored?

Each OS account has its own `~/.elglabs/elgddns/` directory. On Windows, `~` refers to the user's profile directory.

| File | Contents |
| --- | --- |
| `vault.bin` | Each hostname, its API token, zone ID and record IDs encrypted together with XChaCha20-Poly1305 |
| `state.json` | Plaintext cache of IPs, hashed zone and record identifiers, failure flags, verification times and the last successful automatic sync |
| `schedule.json` | Mode, interval in minutes, timing reference and last background check status. The detached worker keeps time in RAM and writes only its first result and changes between success and failure to limit flash wear. No token |
| `worker.lock` | Exclusive lock for the background worker or service. The file can remain after the process stops |
| `sync.lock` | Prevents concurrent syncs. The OS releases the lock when the process exits |

On Unix, the app creates private directories with mode `0700` and files with mode `0600`. If permissions are too broad, check their ownership and modes before retrying. Keep the data directory out of Git and bug reports.

- **macOS** stores the key in the account's local Keychain.
- **Windows** protects the key with the current user's DPAPI.
- **Linux** tries TPM2 and `systemd-creds` when available. For passphrase vaults, the app tries to cache the derived key in the account's kernel keyring until expiry or reboot.
- **Without a system key store**, ElgDDNS derives a key from the passphrase with a random salt and 600,000 rounds of PBKDF2-HMAC-SHA256. The passphrase is never written to the configuration. Use a long, unique passphrase. If you forget it, you will need to set up a new profile.
- **Docker** uses a passphrase supplied by a separate secret mount for background runs. Anyone who can read both the secret and the volume can unlock the vault.

Encryption protects a copied vault file. The running process needs the token in memory to call Cloudflare. Anyone with full control of the device or unlocked session may be able to read it. A token with DNS write access can change other records in the same zone. Use a separate token for each device.

## Manage multiple names

Enter a comma-separated list of full DNS names, for example `example.com, home.example.com, nas.example.net`. All names share this device’s detected public addresses and one schedule. Each name has its own zone, selected A or AAAA records and token. One vault holds up to 16 names. Enter internationalized names in Punycode.

- **Add names** with `E` → `A` in the dashboard or `A` in the CLI menu after sync. Every name in one batch uses the same token. Press `Enter` at the token prompt to reuse the indicated token, or paste a new one. In the dashboard the selected name supplies the default token. The CLI offers the first name’s token.
- **Review each change** before the final confirmation. Declining any preview cancels the batch. The app checks all previews again before writing. If a later Cloudflare request fails, earlier DNS writes can remain in place. Check the affected records and retry. The previous local configuration stays intact if the DNS step fails.
- **Check status** with `←` and `→` on the overview. Press `E` for the list, select a row and press `Enter` to view the full name and each record’s last verification. A failed name does not block the others. Press `U` to check all names and see the first error.
- **Stop managing a name** with `R` in the list or CLI menu and confirm. This leaves the records in Cloudflare. To replace the last remaining name use `E` to edit it. To pause background sync, stop the timer.

**Upgrading from `v0.0.1`** requires no token entry. Before adding the second name, update the executable invoked by the timer. Stop any old detached worker and enable it again with the new build. Restart supervised services with the new executable. Older binaries cannot read the multi-name vault. Returning to a single name restores the original vault format.

## Replace a token or recover a profile

1. If you suspect a leak, [revoke or rotate the token in Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) immediately.
2. In `./elgddns tui`, press `E`, select the name and press `E` again. In the CLI or Lite build, choose `E` after sync. Keep the name with `Enter`, paste the new token and confirm the preview. Repeat for every name that used the old token.
3. Press `U` to verify against Cloudflare. The scheduled task should run under the account that created the vault.

If the vault is inaccessible, stop the schedule and move `~/.elglabs/elgddns/` to a private backup location. Run `./elgddns` again to start setup. Keep the parent `~/.elglabs/` directory intact because other applications may use it.

## Background updates

Run `./elgddns` in a terminal and select `T` after sync, or open `./elgddns tui` and press `S` for **Settings**, then `Enter` for **Timer**. Use `T` as a direct shortcut. Choose `Y` to edit the schedule. Enter a whole number from 1 to 1440 for the number of minutes between IP checks. Pressing `Enter` uses 1 minute on first setup and keeps the displayed interval on later visits. To disable an existing schedule, enter `0` and confirm with `Y`. Choose `N` to leave it unchanged. Pressing `Q` to exit the dashboard leaves the schedule running.

| Mode | After closing the terminal | After logout or reboot |
| --- | --- | --- |
| [systemd user timer](https://www.freedesktop.org/software/systemd/man/latest/systemd.timer.html) | Runs while the account's service manager is active | Requires a user session or [lingering](https://www.freedesktop.org/software/systemd/man/latest/loginctl.html). ElgDDNS never enables lingering automatically |
| cron on Linux, OpenWrt or BSD | The cron daemon runs the program as the account that installed it | Requires a running daemon and a vault that can unlock unattended |
| [macOS LaunchAgent](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) | Continues while the user is signed in | Resumes at login and needs access to the Keychain |
| [Windows Task Scheduler](https://learn.microsoft.com/en-us/windows/win32/taskschd/principal-logontype) | Continues while the user is signed in | Waits for the account that created the DPAPI vault to sign in again |
| `Background / … min` | A detached worker keeps the key in memory and reloads profile changes | Restart the worker after a reboot or when the OS terminates the session |
| [Service or container](services.md) | Runs under a service manager | Can start before login if automatic startup and vault access are configured |

The OS scheduler runs `elgddns --scheduled` every minute. If a check is not due, the process exits before opening the vault or connecting to Cloudflare. At a 7-minute interval, a check at 10:58 makes the next one due at 11:05. Sleep, network outages or another sync can delay a check. Missed checks are not replayed in a burst. A manual check with `U` leaves the interval unchanged.

For a passphrase-only worker, the parent sends the key once over a pipe. The worker holds it in memory. Neither the passphrase nor the token appears in command arguments or the schedule. On Linux, if you use the kernel keyring, reopen the app to enter your passphrase after a reboot. For operation before login or after an SSH disconnect, use a [system service](services.md).

**Reading the overview.** `Last auto sync` advances only when all records in a background run succeed. `DNS verified` shows each record’s most recent verification, including manual checks with `U`. The dashboard reloads the local data every 5 seconds. After an upgrade, the automatic timestamp appears after the first successful background run.

Each run detects each required public IP family once. Each due background check uses one Cloudflare DNS lookup per hostname for both A and AAAA. A match only updates the local timestamps. If someone edits the IP of a managed record without changing its ID, the next run restores the device’s IP. Use a dedicated DDNS hostname. One-off CLI runs may use cached results for up to 6 hours if the IP stays the same. A failed record is retried on the next run. Editing the list resets the time of the last successful automatic sync until the new set passes a full background check.

**Read the `Timer` line.** `Off` means no schedule is enabled. `Stopped` means the worker has exited. `last check failed` indicates an unsuccessful check. For an OS schedule, `overdue` means more than one interval plus 90 seconds has elapsed. The scheduler name reflects the saved configuration. Inspect the actual job with `systemctl --user status elgddns.timer`, `crontab -l`, `launchctl print "gui/$(id -u)/org.elglabs.elgddns"` or the `ELGLabs-elgddns` task in Windows Task Scheduler.

**Upgrading from `elglabs`.** Install `elgddns` beside the previous executable. Keep the old file until you have opened `./elgddns tui`, pressed `T` and confirmed the timer with `Y` and `Enter`. This preserves the interval and switches a matching app-managed job to the new path. Verify the next successful sync before removing the old file. For a manually installed service, update its executable path separately. The vault and profile directory stay in place.

**Upgrading an old 5-minute schedule.** Run the program at its original location and open the timer settings. If prompted, upgrade the old job and select an interval. If a job was edited or points to a different location, review and remove only that job before creating a new one. Keep other crontab entries intact.

On OpenWrt, move `95-elgddns` out of `/etc/hotplug.d/iface/` if you also want to stop event-driven updates. Disabling a schedule or exiting the app leaves existing DNS records intact.

## Troubleshooting

- **Zone missing.** Check that the zone is active, the token is scoped to it and the token can read the zone.
- **Duplicate records.** Use a dedicated DDNS hostname. Avoid overwriting a load-balanced group of records.
- **Record ID changed.** Review the record in Cloudflare, then select the affected name in the list and edit it with `E`. Scheduled runs do not recreate deleted records.
- **HTTPS failed.** Check the system clock, DNS, connectivity and the CA bundle for libcurl. The app ignores proxy environment variables.
- **Updated but unreachable.** Check DNS caches, firewall rules, port forwarding and CGNAT. Public queries for a proxied record may return Cloudflare IPs.

The CLI exits with `0` on success or when you decline confirmation, `1` on error and `2` for invalid arguments.
