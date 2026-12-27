# Start syncing before login

[English README](../../README.md) · [Tiếng Việt](../services.md)

**Just want to close the terminal?** Open `S Settings` on the dashboard. Press `Enter` on `Timer`, confirm and enter the interval in minutes. See [user schedules and detached workers](operations.md#background-updates). This guide covers machines that need to resume syncing at boot, even before anyone signs in.

## Prepare the profile

1. Choose **one** scheduler per profile. Stop the old schedule with `S` → `Enter` → `Y` → `0` → `Enter` → `Y` before switching to a service. Lite users can also change the schedule with `./elglabs`. Check for any manually installed jobs and remove the old ones.
2. Install the correct executable in a fixed location. The Unix examples use an administrator-owned `/usr/local/bin/elglabs`, except for OpenWrt, which uses `/usr/bin/elglabs`. The service account needs permission to execute the program and write to its own data directory.
3. On Linux (except OpenWrt), BSD and macOS, the examples use a dedicated `elgddns` account with home directory `/var/lib/elgddns`. Create the account and a group with the same name using the tools for your OS. Make the service account the owner of the home directory and set its mode to `0700`. Initialize the vault **once** in an interactive terminal. On systems with `sudo`, run this command.

```sh
sudo -u elgddns env HOME=/var/lib/elgddns ELGDDNS_SERVICE=1 /usr/local/bin/elglabs
```

This creates a passphrase vault independent of a graphical login session. Its data directory is `/var/lib/elgddns/.elglabs/elgddns/`. If an existing Keychain vault requires login, create a separate service profile. Keep the original vault in its original account.

## Settings

| Variable | Value |
| --- | --- |
| `ELGDDNS_SERVICE` | `1` starts a continuous loop in a non-interactive session. The service manager supervises and restarts the process |
| `ELGDDNS_INTERVAL_MINUTES` | A whole number from 1 to 1440. The default is 1. Edit the service configuration and restart it to apply a change |
| `ELGDDNS_PASSPHRASE_FILE` | Absolute path to a file holding the vault passphrase. Only passphrase vaults need this. When unset, the service can read `elgddns_passphrase` from systemd's `CREDENTIALS_DIRECTORY` |

The secret file holds one line containing the **vault passphrase**. Keep the API token out of this file. On Unix use a regular file owned by the service account with permissions `0400` or `0600`. Keep it outside the vault directory. Prefer a secret manager that supplies the file in memory before startup. Keep the passphrase out of environment variables, command arguments and scripts. Anyone able to read both the file and the vault can unlock the vault. Once a service manages updates, use its service manager to change or stop them.

## Linux with systemd

The [systemd unit](../../packaging/services/elgddns.service) uses `LoadCredentialEncrypted`. If your system supports [systemd-creds](https://www.freedesktop.org/software/systemd/man/latest/systemd-creds.html), supply the same passphrase used during setup. Run these commands from the repository root in an administrator shell. Stop if the destination file already belongs to another service.

```sh
install -d -m 0700 /etc/credstore.encrypted
systemd-ask-password 'ElgDDNS vault passphrase' | systemd-creds encrypt --name=elgddns_passphrase - /etc/credstore.encrypted/elgddns_passphrase
install -m 0644 packaging/services/elgddns.service /etc/systemd/system/elgddns.service
systemctl daemon-reload
systemctl enable --now elgddns.service
systemctl status elgddns.service
```

To check every 7 minutes, run `systemctl edit elgddns.service`, add these two lines, save, then run `systemctl restart elgddns.service`.

```ini
[Service]
Environment=ELGDDNS_INTERVAL_MINUTES=7
```

If your systemd version lacks encrypted credentials, replace `LoadCredentialEncrypted` with `Environment=ELGDDNS_PASSPHRASE_FILE=/run/secrets/elgddns_passphrase` and supply the file as described above. Stop and disable the service with `systemctl disable --now elgddns.service`.

## OpenRC

The [OpenRC script](../../packaging/services/elgddns.openrc) uses `supervise-daemon`. Copy it to `/etc/init.d/elgddns` with mode `0755`. Provide the passphrase at `/run/secrets/elgddns_passphrase`. Customize `elgddns_minutes` and `elgddns_secret` in `/etc/conf.d/elgddns`. Run `rc-update add elgddns default` and `rc-service elgddns start`. To stop and disable it, run `rc-service elgddns stop` and `rc-update del elgddns default`.

## OpenWrt

The [procd script](../../packaging/services/elgddns.procd) uses `HOME=/root`. Initialize the vault with `HOME=/root ELGDDNS_SERVICE=1 /usr/bin/elglabs`. Provide the passphrase at `/var/run/secrets/elgddns_passphrase` on each boot. Copy the script to `/etc/init.d/elgddns` with mode `0755`. Adjust the number of minutes on the `procd_set_param env` line. Run `/etc/init.d/elgddns enable` and `/etc/init.d/elgddns start`. To stop and disable it, run `/etc/init.d/elgddns stop` and `/etc/init.d/elgddns disable`.

## FreeBSD

The [rc.d script](../../packaging/services/elgddns.freebsd) uses [daemon(8)](https://man.freebsd.org/cgi/man.cgi?query=daemon&sektion=8). Copy it to `/usr/local/etc/rc.d/elgddns` with mode `0755`. Provide the passphrase at `/var/run/secrets/elgddns_passphrase`. Set `elgddns_enable="YES"` and `elgddns_minutes="1"` in `/etc/rc.conf`. Set `elgddns_secret` there if needed. Run `service elgddns start`. To stop and disable it, run `service elgddns stop` and set `elgddns_enable="NO"`.

## macOS

Use the in-app schedule for a signed-in user. For operation before login, use the [LaunchDaemon](../../packaging/services/org.elglabs.elgddns.server.plist) with the dedicated service profile above. Supply the secret at `/var/run/secrets/elgddns_passphrase`. Copy the plist into `/Library/LaunchDaemons/` with owner `root:wheel` and mode `0644`. Check it with `plutil -lint` and load it with `sudo launchctl bootstrap system /Library/LaunchDaemons/org.elglabs.elgddns.server.plist`. Inspect it with `sudo launchctl print system/org.elglabs.elgddns.server`. To stop it, run `sudo launchctl bootout system/org.elglabs.elgddns.server` and move the plist out of LaunchDaemons.

## Windows and Windows Server

Run `elglabs.exe` in a terminal under the Windows account that will run the task. Keep the **Windows DPAPI** vault and choose `N` when prompted to enable the in-app schedule. Put [elgddns.cmd](../../packaging/services/elgddns.cmd) beside the executable in a permanent directory writable only by administrators.

In Task Scheduler, create a task named `ElgDDNS Server`. Select the account that created the vault, choose **Run whether user is logged on or not** and add the **At startup** trigger. If you installed in `C:\Program Files\ElgDDNS`, use `C:\Windows\System32\cmd.exe` with the arguments `/d /c ""C:\Program Files\ElgDDNS\elgddns.cmd""`. Configure retries on failure and choose **Do not start a new instance**. Remove the [default 72-hour runtime limit](https://learn.microsoft.com/en-us/windows/win32/taskschd/tasksettings-executiontimelimit). On laptops, check the battery settings too.

Enter the account credentials directly into Task Scheduler when prompted. Leave **Do not store password** unchecked because [S4U restricts access to the network and encrypted data](https://learn.microsoft.com/en-us/windows/win32/taskschd/principal-logontype). Keep the original account because the DPAPI vault is tied to it. Select **Run** to test immediately. Use **Disable** and **End** to stop. Edit the interval in the cmd file and restart the task to apply it.

## Docker and other supervisors

See the [Docker example with a restart policy](platforms.md#docker). With runit, s6 or another supervisor, execute the binary directly with `ELGDDNS_SERVICE=1` and stdin redirected from `/dev/null`. Set the home directory and provide the passphrase as above. The process stays in the foreground for supervision. No additional cron job is needed.

## Verify the installation

Check the account, vault path and service status. Close the terminal, wait one interval and check the service manager's logs. If the IP is stable, ElgDDNS may return `Unchanged` and leave the cache untouched. Test logout and reboot before relying on the service to ensure it can unlock the vault at startup.
