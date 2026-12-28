"""Exercise the Rust CLI and TUI offline in a disposable source tree."""

import argparse
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import tempfile
import termios
import time

ROOT = Path(__file__).resolve().parents[2]
TOKEN = b"fixture_testing_local_only"
OTHER_TOKEN = b"fixture_second_account_only"
PASSWORD = b"a-local-passphrase"
WIDTH, HEIGHT = 105, 27
MENU = b"Settings > "
DONE = (MENU, b"\r")
TIMER = (MENU, b"t\r")


def build(directory):
    # Replace both backends in the isolated copy. No mock switch, URL
    # override or test-only credential handling ships in the actual binary.
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(ROOT / name, directory)
    shutil.copytree(ROOT / "src", directory / "src")
    for name in ("rustls.rs", "system.rs"):
        shutil.copy(Path(__file__).with_name("fixture.rs"), directory / "src/http" / name)
    (directory / "src/http/wan.rs").write_text(
        "#[cfg(target_os=\"linux\")]\npub(super) fn ipv4() -> Option<std::net::IpAddr> { None }\n"
    )
    # Force a passphrase, without accessing the real platform key store.
    vault = directory / "src/vault.rs"
    src = vault.read_text()
    start = src.index("    pub fn native()")
    end = src.index("    pub fn method(", start)
    src = src[:start] + "    pub fn native() -> Result<Option<Self>> { Ok(None) }\n" + src[end:]
    start = src.index("    pub fn cache_for_boot(")
    end = src.index("    pub fn seal(", start)
    src = src[:start] + "    pub fn cache_for_boot(&self) -> bool { false }\n" + src[end:]
    vault.write_text(src)
    target = directory / "build"
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--target-dir", str(target)],
        cwd=directory, check=True,
    )
    return target / "release/elgddns"


def terminal(exe, home, steps, tui=False, expected=0, hangup=False):
    pid, fd = pty.fork()
    if pid == 0:
        fcntl.ioctl(1, termios.TIOCSWINSZ, struct.pack("HHHH", HEIGHT, WIDTH, 0, 0))
        env = {
            "HOME": str(home), "TERM": "xterm-256color",
            "COLORTERM": "truecolor", "LC_ALL": "C.UTF-8",
        }
        os.execve(exe, [str(exe)] + (["tui"] if tui else []), env)
    data = b""
    status = None
    try:
        for prompt, answer in steps:
            start = len(data)
            until = time.monotonic() + 15
            while True:
                if isinstance(prompt, str):
                    # A repaint can leave some characters unchanged. Look
                    # for the resulting text on screen, not one PTY write.
                    try:
                        if prompt in final_screen(data):
                            break
                    except UnicodeDecodeError:
                        pass  # The last UTF-8 glyph is still in flight.
                elif prompt in data[start:]:
                    break
                if time.monotonic() > until:
                    raise RuntimeError(f"Timed out waiting for {prompt!r}")
                if not select.select([fd], [], [], 0.2)[0]:
                    continue
                chunk = os.read(fd, 10000)
                assert chunk, "Unexpected terminal exit"
                data += chunk
            if callable(answer):
                answer()
            else:
                os.write(fd, answer)
        if hangup:
            # Close the PTY master while the dashboard is still in the
            # foreground. A normal Q would instead restore the terminal.
            os.close(fd)
            fd = None
            until = time.monotonic() + 5
            while time.monotonic() < until:
                done, code = os.waitpid(pid, os.WNOHANG)
                if done:
                    status = code
                    assert os.waitstatus_to_exitcode(status) in (-signal.SIGHUP, 1)
                    assert all(secret not in data for secret in (TOKEN, OTHER_TOKEN, PASSWORD))
                    return data
                time.sleep(0.05)
            raise RuntimeError("The foreground process survived the hangup")
        while True:
            if not select.select([fd], [], [], 15)[0]:
                raise RuntimeError("Timed out waiting for exit")
            try:
                chunk = os.read(fd, 4096)
            except OSError:
                break
            if not chunk:
                break
            data += chunk
        _, status = os.waitpid(pid, 0)
        assert os.waitstatus_to_exitcode(status) == expected
        assert all(secret not in data for secret in (TOKEN, OTHER_TOKEN, PASSWORD))
        return data
    finally:
        if status is None:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        if fd is not None:
            os.close(fd)


def final_screen(data):
    """Replay Ratatui's absolute positions and single-column text in this PTY."""
    cells = [" "] * (WIDTH * HEIGHT)
    position = 0
    output = data.split(b"\x1b[?1049l", 1)[0].decode()
    for match in re.finditer(r"\x1b\[([0-9;?]*)([a-zA-Z])|([^\x1b]+)", output):
        params, command, run = match.groups()
        if command == "H":
            row, col = map(int, params.split(";"))
            position = (row - 1) * WIDTH + col - 1
        elif run:
            cells[position:position + len(run)] = run
            position += len(run)
        else:
            assert command in ("m", "h", "l"), f"Unexpected CSI {command}"
    return "\n".join("".join(cells[i:i + WIDTH]) for i in range(0, len(cells), WIDTH))


def exercise(exe, home):
    ip = home / "ip"
    ip.write_text("1.1.1.1")
    initial = [
        (b"Hostname > ", b"home.example.com\r"),
        (b"API token > ", TOKEN + b"\r"),
    ]
    yes = (b"Confirm [y/N] > ", b"y\r")
    no = (b"Confirm [y/N] > ", b"n\r")
    unlock = (b"passphrase > ", PASSWORD + b"\r")
    profile = home / ".elglabs" / "elgddns"
    record = home / "record.json"

    data = terminal(exe, home, initial + [no])
    assert b"Cancelled" in data
    assert not (profile / "vault.bin").exists() and not record.exists()

    # At 105x27 the Next button covers column 15 on row 22. A drag must
    # leave the hostname editable. A subsequent click advances the form.
    data = terminal(exe, home, [
        (b"F4 Safe view", b"\x1b[200~home.example\x1b[201~"),
        (b"home.example", b"\x1b[<0;15;22M\x1b[<32;16;22M\x1b[<0;15;22m"
                          b"\x1b[200~.com\x1b[201~"),
        (b".com", b"\x1b[<0;15;22M\x1b[<0;15;22m"),
        (b"Cloudflare API token", b"\x04"),
    ], tui=True)
    assert b"\x1b[?1006l" in data and b"\x1b[?1049l" in data
    assert not (profile / "vault.bin").exists() and not record.exists()

    data = terminal(exe, home, initial + [yes, unlock, unlock, no])
    assert b"synchronized" in data
    for item in profile.iterdir():
        assert all(value not in item.read_bytes() for value in (TOKEN, OTHER_TOKEN, PASSWORD))
    assert json.loads(record.read_text())["content"] == "1.1.1.1"

    stamp = (profile / "state.json").stat().st_mtime_ns
    data = terminal(exe, home, [unlock, DONE])
    assert b"Unchanged" in data and b"Timer  Off" in data
    assert b"R Remove" not in data and b"A Add names" in data
    assert (profile / "state.json").stat().st_mtime_ns == stamp
    assert "last_background" not in json.loads((profile / "state.json").read_text())

    ip.write_text("1.0.0.1")
    data = terminal(exe, home, [unlock, DONE])
    assert b"Updated" in data and json.loads(record.read_text())["content"] == "1.0.0.1"
    data = terminal(exe, home, [(b"passphrase > ", b"invalid-test\r")], expected=1)
    assert b"Cannot unlock" in data

    # Force a slow offline response and change display settings while busy.
    # Ratatui can leave individual cells unchanged between frames.
    (home / "slow").touch()
    data = terminal(exe, home, [
        (b"Vault passphrase", PASSWORD + b"\r"),
        (b"OVERVIEW", b"\x1bOQ"),  # F2 gives native selection back to the terminal.
        (b"\x1b[?1006l", b"\x1bOQ"),
        (b"\x1b[?1006h", b"u"),
        (b"WORKING", b"\x1bOR"),  # F3
        (b"Animate", b"\x1bOS"),  # F4
        (b"Verified", b"q"),
    ], tui=True)
    screen = final_screen(data)
    assert "home.example.com" in screen and "1.0.0.1" in screen
    assert "DNS verified" in screen and "A  Verified" in screen
    assert "last_background" not in json.loads((profile / "state.json").read_text())
    assert data.count(b"\x1b[?1006h") == 2
    assert data.count(b"\x1b[?1006l") == 2
    assert data.index(b"WORKING") < data.index(b"HD pixels") < data.index(b"Verified")
    assert b"\x1b[?1004l" in data and b"\x1b[?2004l" in data
    assert b"\x1b[?1049l" in data
    (home / "slow").unlink()
    assert not (profile / "schedule.json").exists()
    print("Offline CLI and TUI scenarios passed.")


def exercise_names(exe, home):
    home.mkdir()
    ip = home / "ip"
    ip.write_text("1.1.1.1")
    lookups = home / "lookups"
    profile = home / ".elglabs" / "elgddns"
    vault = profile / "vault.bin"
    cache = profile / "state.json"
    files = [home / name for name in ("record.json", "apex.json", "net.json")]
    yes = (b"Confirm [y/N] > ", b"y\r")
    no = (yes[0], b"n\r")
    unlock = (b"passphrase > ", PASSWORD + b"\r")
    add = (MENU, b"a\r")
    remove = (MENU, b"r\r")
    edit = (MENU, b"e\r")
    number = b"Number > "
    hostname = b"Hostname > "
    token = b"API token > "
    initial = [(hostname, b"Home.example.com., example.com, example.net\r"), (token, TOKEN + b"\r")]

    # Cancel at the last preview. No preceding name should be applied.
    data = terminal(exe, home, initial + [yes, yes, no])
    assert b"Apply all 3" in data and not vault.exists()
    assert not any(p.exists() for p in files)
    assert lookups.read_text().splitlines() == ["A", "AAAA"]
    # An approved batch may fail after a successful remote write.
    # Retry safely by adopting the previously created record.
    partial = home / "reject-apex.json"
    partial.touch()
    data = terminal(exe, home, initial + [yes, yes, yes, unlock, unlock], expected=1)
    assert b"Some names were applied" in data and not vault.exists()
    assert files[0].exists() and not files[1].exists() and not files[2].exists()
    partial.unlink()
    lookups.write_text("")
    terminal(exe, home, initial + [yes, yes, yes, unlock, unlock, no])
    assert lookups.read_text().splitlines() == ["A", "AAAA"]
    assert all(json.loads(p.read_text())["content"] == "1.1.1.1" for p in files)
    assert len(json.loads(cache.read_text())["entries"]) == 3
    before = vault.read_bytes()
    assert json.loads(before)["header"]["version"] == 2

    # A failed write must keep the original collection intact.
    reject = home / "reject-nas.json"
    reject.touch()
    data = terminal(exe, home, [unlock, add, (hostname, b"nas.example.com\r"),
                                 (token, b"\r"), yes], expected=1)
    assert b"Simulated Cloudflare write failure." in data
    assert not (home / "nas.json").exists() and vault.read_bytes() == before
    reject.unlink()

    # Both duplicates and inaccessible zones leave the old collection intact.
    decline = (b"Retry [y/N] > ", b"n\r")
    data = terminal(exe, home, [unlock, add, (hostname, b"HOME.EXAMPLE.COM.\r"), decline, DONE])
    assert b"Duplicate hostname" in data and token not in data
    data = terminal(exe, home, [unlock, add, (hostname, b"vpn.example.org\r"),
                                 (token, b"\r"), decline, DONE])
    assert b"Zone not found" in data and b"Could not check vpn.example.org" in data
    assert vault.read_bytes() == before

    # A second token belongs to a different account. Every transport call
    # in the fixture asserts the expected credential, record and zone.
    def paste(value):
        return b"\x1b[200~" + value + b"\x1b[201~"

    # Reject multiline pastes as a whole instead of using a saved token.
    data = terminal(exe, home, [unlock, add, (hostname, b"vpn.example.org\r"),
                                 (token, paste(TOKEN + b"\n" + OTHER_TOKEN))], expected=1)
    assert b"Paste one non-empty line" in data and vault.read_bytes() == before
    assert data.count(b"\x1b[?2004h") == data.count(b"\x1b[?2004l") == 2
    # A single final newline from the clipboard is not a submission.
    data = terminal(exe, home, [
        (b"passphrase > ", paste(PASSWORD + b"\n") + b"\r"),
        add, (hostname, b"vpn.example.org\r"),
        (token, paste(OTHER_TOKEN + b"\r\n") + b"\r"), yes, DONE,
    ])
    assert data.count(b"\x1b[?2004h") == data.count(b"\x1b[?2004l") == 2
    files.append(home / "vpn.json")
    ip.write_text("8.8.4.4")
    lookups.write_text("")
    failure = home / "fail-apex.json"
    failure.touch()
    data = terminal(exe, home, [unlock, DONE], expected=1)
    assert lookups.read_text() == "A\n"
    assert b"example.com  A  Simulated Cloudflare failure" in data
    assert data.count(b"Updated") == 3
    assert [json.loads(p.read_text())["content"] for p in files] == [
        "8.8.4.4", "1.1.1.1", "8.8.4.4", "8.8.4.4"
    ]
    assert len(json.loads(cache.read_text())["failed"]) == 1
    failure.unlink()
    data = terminal(exe, home, [unlock, DONE])
    assert data.count(b"Updated") == 1 and data.count(b"Unchanged") == 3
    assert "failed" not in json.loads(cache.read_text())
    for item in profile.iterdir():
        for value in (TOKEN, OTHER_TOKEN, PASSWORD, b"example."):
            assert value not in item.read_bytes()

    # A token-only change can leave the name untouched. Editing and removing
    # another name never deletes records or writes through an old session.
    terminal(exe, home, [unlock, edit, (number, b"4\r"), (hostname, b"\r"),
                         (token, OTHER_TOKEN + b"\r"), yes, DONE])
    before = vault.read_bytes()
    terminal(exe, home, [unlock, remove, (number, b"2\r"), no, DONE])
    assert vault.read_bytes() == before
    terminal(exe, home, [unlock, edit, (number, b"2\r"), (hostname, b"nas.example.com\r"),
                         (token, b"\r"), yes, DONE])
    assert files[1].exists() and (home / "nas.json").exists()

    def concurrent_edit():
        terminal(exe, home, [unlock, remove, (number, b"4\r"), yes, DONE])

    data = terminal(exe, home, [unlock, (MENU, concurrent_edit), (b"", b"r\r"),
                                 (number, b"1\r"), yes], expected=1)
    assert b"Settings changed" in data
    assert len(json.loads(cache.read_text())["entries"]) == 3
    assert files[3].exists()
    for n in (3, 2):
        terminal(exe, home, [unlock, remove, (number, f"{n}\r".encode()), yes, DONE])
    assert json.loads(vault.read_bytes())["header"]["version"] == 1
    assert len(json.loads(cache.read_text())["entries"]) == 1
    assert b"Keep one hostname" in terminal(exe, home, [unlock, remove, DONE])
    # Enroll an existing AAAA alongside an A and another IPv4-only zone.
    # A token edit while IPv6 is down must keep the original AAAA ID.
    (home / "ipv6-record").touch()
    online = home / "v6-online"
    online.touch()
    terminal(exe, home, [unlock, edit, (hostname, b"\r"), (token, b"\r"), yes,
                         add, (hostname, b"example.net\r"), (token, b"\r"), yes, DONE])
    before = json.loads(cache.read_text())
    assert len(before["entries"]) == 3
    v6 = next(e for e in before["entries"] if ":" in e["ip"])
    online.unlink()
    data = terminal(exe, home, [unlock, edit, (number, b"1\r"), (hostname, b"\r"),
                               (token, TOKEN + b"\r"), yes, DONE], expected=1)
    assert b"Keep   AAAA (IP unavailable, retry next sync)" in data
    saved = json.loads(cache.read_text())
    assert v6 in saved["entries"] and saved["failed"] == [v6["id"]]
    online.touch()
    data = terminal(exe, home, [unlock, DONE])
    assert b"AAAA  2606:4700:4700::1111  Verified" in data
    assert "failed" not in json.loads(cache.read_text())
    print("Multiple zones, token isolation, partial failure, edit and local removal passed.")


def exercise_names_tui(exe, home):
    home.mkdir()
    (home / "ip").write_text("1.1.1.1")
    profile = home / ".elglabs" / "elgddns"
    unlock = (b"Vault passphrase", PASSWORD + b"\r")
    data = terminal(exe, home, [
        ("01 / 03", b"\x1b[200~home.example.com, example.net\x1b[201~\r"),
        ("Cloudflare API token", TOKEN + b"\r"),
        ("Review 1/2", b"y"),
        ("Apply all 2", b"y"),
        ("Vault passphrase", PASSWORD + b"\r"), ("Repeat passphrase", PASSWORD + b"\r"),
        ("Enable background updates?", b"n"),
        ("[1/2", b"\x1b[C"),
        ("[2/2", b"\x1b[D"),
        ("[1/2", b"se"),
        ("Enter View", b"a"),
        ("01 / 03", b"nas.example.com\r"),
        ("Enter reuses the token for home.example.com", b"\r"),
        ("Apply DNS and encrypt settings?", b"y"),
        ("Settings saved.", b"q"),
    ], tui=True)
    screen = final_screen(data)
    assert "nas.example.com" in screen and "[3/3" in screen and "U Sync all" in screen
    assert "DNS verified" in screen
    assert (home / "nas.json").exists()

    def click(col, row):
        return f"\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m".encode()

    # Select a different host, then edit just its name and reuse its token.
    data = terminal(exe, home, [
        unlock, (b"OVERVIEW", b"e"), ("Enter View", click(32, 13)),
        ("2 / 3", click(51, 22)),
        ("Enter keeps example.net", b"example.com\r"),
        ("Cloudflare API token", b"\r"),
        ("Stop syncing example.net", b"y"),
        ("Settings saved.", b"q"),
    ], tui=True)
    assert "example.com   [2/3" in final_screen(data)
    assert (home / "net.json").exists() and (home / "apex.json").exists()
    # A manual run jumps to the failed name and still updates the last.
    failure = home / "fail-apex.json"
    failure.touch()
    (home / "ip").write_text("1.0.0.1")
    data = terminal(exe, home, [
        unlock, (b"OVERVIEW", b"u"),
        ("Simulated Cloudflare failure.", b"e"),
        ("Failed", b"\x03"),
    ], tui=True)
    screen = final_screen(data)
    assert any("example.com" in line and "Failed" in line for line in screen.splitlines())
    assert json.loads((home / "nas.json").read_text())["content"] == "1.0.0.1"
    failure.unlink()
    # Cancelling removal returns to the same selection. Confirming it
    # drops the local binding only and leaves the old record untouched.
    data = terminal(exe, home, [
        unlock, (b"OVERVIEW", b"e"), ("Enter View", b"\x1b[B"),
        ("2 / 3", b"r"), ("Stop syncing this hostname?", b"n"),
        ("Enter View", click(91, 22)), ("Stop syncing this hostname?", b"y"),
        ("Settings saved.", b"e"), ("Enter View", b"\x1b[A"),
        ("1 / 2", b"\r"), ("[1/2", b"q"),
    ], tui=True)
    assert "home.example.com" in final_screen(data)
    assert json.loads((home / "apex.json").read_text())["content"] == "1.1.1.1"
    assert len(json.loads((profile / "state.json").read_text())["entries"]) == 2
    assert "failed" not in json.loads((profile / "state.json").read_text())
    print("Dashboard batch review, name selection, mouse, failed sync and removal passed.")


def exercise_input_guards(exe, home):
    home.mkdir()
    (home / "ip").write_text("1.1.1.1")
    profile = home / ".elglabs" / "elgddns"
    data = terminal(exe, home, [
        ("01 / 03", b"\r"), ("This field is required", "hôme.example.com\r".encode()),
        ("Use ASCII or Punycode", b""),
        ("Backspace  Clear", b"\x1b[<0;15;22M\x1b[<0;15;22m"),
        ("Separate full names", b"home.example.com,example.net\r"),
        ("Cloudflare API token", TOKEN + b"\r"),
        ("Review 1/2", b"y"), ("Apply all 2", b"y"),
        ("Vault passphrase", PASSWORD + b"\r"), ("Repeat passphrase", PASSWORD + b"\r"),
        ("Enable background updates?", b"n"), ("[1/2", b"q"),
    ], tui=True)
    assert "hme.example.com" not in final_screen(data)
    before = (profile / "vault.bin").read_bytes()
    unlock = ("Vault passphrase", PASSWORD + b"\r")
    # Modified shortcuts, pasted input and Enter cannot approve removal.
    data = terminal(exe, home, [
        unlock, ("OVERVIEW", b"er"), ("Stop syncing this hostname?", b"\x19\x1by\x1b[200~y\x1b[201~\r"),
        ("Enter View", b"\x03"),
    ], tui=True)
    assert "N/Enter  Cancel" in data.decode() and "HOSTNAMES" in final_screen(data)
    assert before == (profile / "vault.bin").read_bytes()
    for action, prompt in [
        (b"see\r", "Enter reuses the token"),
        (b"sty", "Interval in minutes"),
        (b"er", "Stop syncing this hostname?"),
    ]:
        data = terminal(exe, home, [unlock, ("OVERVIEW", action), (prompt, b"\x03")], tui=True)
        assert b"\x1b[?1049l" in data and b"\x1b[?1006l" in data
    assert not (profile / "schedule.json").exists()
    assert before == (profile / "vault.bin").read_bytes()
    print("Invalid characters, cancellation, modified keys and terminal restoration passed.")


def exercise_recovery(exe, home):
    home.mkdir()
    (home / "ip").write_text("1.1.1.1")
    profile = home / ".elglabs" / "elgddns"
    vault = profile / "vault.bin"
    retry = (b"Retry [y/N] > ", b"y\r")
    token = b"API token > "
    phrase = b"passphrase > "
    confirm = b"Confirm [y/N] > "
    data = terminal(exe, home, [
        (b"Hostname > ", b"home.example.com,nas.example.com\r"),
        (token, b"short\r"), retry,
        (token, TOKEN + b"\r"), (confirm, b"y\r"), (confirm, b"y\r"),
        (phrase, b"short\r"), retry,
        (phrase, PASSWORD + b"\r"), (phrase, b"different-secret\r"), retry,
        (phrase, PASSWORD + b"\r"), (phrase, PASSWORD + b"\r"), (confirm, b"n\r"),
    ])
    assert data.count(b"Hostname > ") == 1 and data.count(token) == 2
    assert b"Passphrases did not match." in data and b"different-secret" not in data
    assert data.count(b"Apply all 2") == 1 and b"at least 12 characters" in data
    before = vault.read_bytes()
    unlock = ("Vault passphrase", PASSWORD + b"\r")
    data = terminal(exe, home, [
        unlock, ("OVERVIEW", b"ea"), ("01 / 03", b"home.example.com\r"),
        ("Duplicate hostname", b"\r"), ("01 / 03", b"example.net,vpn.example.org\r"),
        ("Enter reuses the token", b"\r"), ("Could not check vpn.example.org", b"\x1b"),
        ("Enter View", b"\x03"),
    ], tui=True)
    assert "HOSTNAMES" in final_screen(data) and vault.read_bytes() == before
    assert not (home / "net.json").exists() and not (home / "vpn.json").exists()
    data = terminal(exe, home, [
        unlock, ("OVERVIEW", b"ea"), ("01 / 03", b"vpn.example.org\r"),
        ("Enter reuses the token", b"short\r"), ("Enter the token again", b"\r"),
        ("Cloudflare API token", b"\r"), ("Could not check vpn.example.org", b"\r"),
        ("Cloudflare API token", OTHER_TOKEN + b"\r"),
        ("Apply DNS and encrypt settings?", b"y"), ("Settings saved.", b"q"),
    ], tui=True)
    assert "vpn.example.org   [3/3" in final_screen(data)
    assert (home / "vpn.json").exists() and not (home / "net.json").exists()
    print("Field retries kept valid names and reported the failing host before any writes.")


def exercise_two_windows(exe, home):
    home.mkdir()
    (home / "ip").write_text("1.1.1.1")
    yes = (b"Confirm [y/N] > ", b"y\r")
    no = (yes[0], b"n\r")
    unlock = (b"passphrase > ", PASSWORD + b"\r")
    terminal(exe, home, [(b"Hostname > ", b"home.example.com,nas.example.com,example.net\r"),
                         (b"API token > ", TOKEN + b"\r"), yes, yes, yes, unlock, unlock, no])

    def remove(number):
        terminal(exe, home, [unlock, (MENU, b"r\r"), (b"Number > ", f"{number}\r".encode()),
                             yes, DONE])

    data = terminal(exe, home, [
        ("Vault passphrase", PASSWORD + b"\r"), ("OVERVIEW", b"\x1b[D"),
        ("example.net   [3/3", lambda: remove(1)),
        ("example.net   [2/2", b"e"),
        ("Enter View", lambda: remove(2)),
        ("Hostnames reloaded.", b"q"),
    ], tui=True)
    screen = final_screen(data)
    assert "nas.example.com" in screen and "example.net" not in screen
    assert "DNS verified" in screen and "No local verification" not in screen
    assert (home / "record.json").exists() and (home / "net.json").exists()
    print("Dashboard followed CLI changes and preserved the selected name.")


def exercise_settings(exe, home):
    profile = home / ".elglabs" / "elgddns"
    before = {name: (profile / name).read_bytes() for name in ("vault.bin", "state.json")}
    unlock = (b"Vault passphrase", PASSWORD + b"\r")

    def click(col, row):
        return f"\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m".encode()

    # Test the rendered hit areas at 105x27, including Esc Back and Q Close UI.
    data = terminal(exe, home, [
        unlock,
        (b"OVERVIEW", click(52, 22)),
        (b"SETTINGS", click(15, 16)),  # Animation
        (b"Enter Toggle", click(15, 17)),  # Pixel mode
        (b"ASCII", click(94, 25)),  # Esc Back
        (b"OVERVIEW", click(91, 22)),  # Q Close UI
    ], tui=True)
    menu = final_screen(data.rsplit(b"OVERVIEW", 1)[0])
    for label in ("Timer", "Hostnames & tokens", "Colors", "Animation", "Pixel mode", "Mouse"):
        assert label in menu
    assert any("Animation" in row and "Off" in row for row in menu.splitlines())
    assert any("Pixel mode" in row and "ASCII" in row for row in menu.splitlines())
    screen = final_screen(data)
    assert "S Settings" in screen and "Q Close UI" in screen and "U Sync" in screen
    assert "E Edit" not in screen and "S Timer" not in screen and "F3 Pause" not in screen
    assert "Background sync is off." in screen

    # Walk into the profile editor and cancel back to the same row.
    # Toggle mouse selection, restore it and return to the overview.
    data = terminal(exe, home, [
        unlock,
        (b"OVERVIEW", b"s"),
        (b"SETTINGS", b"\x1b[B\r"),
        ("Enter View", b"e"),
        (b"01 / 03", b"\x1b"),
        ("Enter View", b"\x1b"),
        ("SETTINGS", b"\x1bOQ"),
        (b"\x1b[?1006l", b"\x1bOQ"),
        (b"\x1b[?1006h", b"\x1b"),
        (b"OVERVIEW", b"q"),
    ], tui=True)
    assert "Q Close UI" in final_screen(data)
    assert data.count(b"\x1b[?1006l") == 2
    assert data.count(b"\x1b[?1006h") == 2
    assert all((profile / name).read_bytes() == old for name, old in before.items())
    assert not (profile / "schedule.json").exists()
    print("Dashboard, settings navigation, mouse and cancellation checks passed.")


def worker_active(profile):
    with (profile / "worker.lock").open("r+") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
        return False


def exercise_headless(exe, home):
    # Exercise the exact commands used by the scheduler and the service.
    # Everything here, including the passphrase file, lives under a tempdir.
    profile = home / ".elglabs" / "elgddns"
    config = profile / "schedule.json"
    record = home / "record.json"
    ip = home / "ip"
    secret = home / "service-secret"
    secret.write_bytes(PASSWORD)
    secret.chmod(0o600)
    env = {
        "HOME": str(home),
        "ELGDDNS_SERVICE": "1",
        "ELGDDNS_PASSPHRASE_FILE": str(secret),
        "ELGDDNS_INTERVAL_MINUTES": "7",
    }

    def run(*args, expected=0):
        result = subprocess.run([exe, *args], env=env, stdin=subprocess.DEVNULL,
                                capture_output=True, timeout=10)
        assert result.returncode == expected, result.stderr
        assert PASSWORD not in result.stdout + result.stderr
        assert TOKEN not in result.stdout + result.stderr
        assert b"Confirm" not in result.stdout
        return result

    def write(mode, minutes, last):
        config.write_text(json.dumps(dict(mode=mode, minutes=minutes, last_attempt=last)))
        config.chmod(0o600)

    ip.write_text("8.8.8.8")
    for mode in ("off", "worker"):
        write(mode, 1, 0)
        run("--scheduled")
        assert json.loads(record.read_text())["content"] != "8.8.8.8"
    write("cron", 0, 0)
    run("--scheduled", expected=1)
    write("cron", 90, 0)
    run(expected=1)  # A supervisor must not duplicate an existing timer.
    secret.chmod(0o644)
    run("--scheduled", expected=1)
    assert not json.loads(config.read_text())["success"]
    secret.chmod(0o600)
    write("cron", 90, 0)
    run("--scheduled")
    assert json.loads(config.read_text())["success"]
    assert json.loads(record.read_text())["content"] == "8.8.8.8"
    # An unchanged WAN address must not hide a stale DNS record. A good
    # check advances verification without PATCH, a failed read never does.
    cache = profile / "state.json"
    saved = json.loads(cache.read_text())
    saved["entries"][0]["verified"] = int(time.time()) - 600
    saved.pop("last_background", None)  # Simulate an older state.json.
    cache.write_text(json.dumps(saved))
    stamp = record.stat().st_mtime_ns
    write("launchd", 1, int(time.time()) - 65)
    # Leave the overview open while a separate scheduled invocation checks
    # a stable address. The UI must refresh both timestamps on its own.
    data = terminal(exe, home, [
        (b"Vault passphrase", PASSWORD + b"\r"),
        ("DNS verified 10 min ago", lambda: run("--scheduled")),
        ("Last auto sync", b"q"),
    ], tui=True)
    screen = final_screen(data)
    assert "DNS verified" in screen and "10 min ago" not in screen
    assert "Closing the UI keeps the timer on." in screen
    assert json.loads(cache.read_text())["entries"][0]["verified"] > saved["entries"][0]["verified"]
    assert json.loads(cache.read_text())["last_background"] >= json.loads(config.read_text())["last_attempt"]
    assert record.stat().st_mtime_ns == stamp
    # A manual verification may be newer than the last automatic one.
    saved = json.loads(cache.read_text())
    saved["last_background"] = int(time.time()) - 600
    cache.write_text(json.dumps(saved))
    data = terminal(exe, home, [
        (b"Vault passphrase", PASSWORD + b"\r"),
        (b"OVERVIEW", b"u"),
        (b"Verified", b"q"),
    ], tui=True)
    assert "Last auto sync  10 min ago" in final_screen(data.split(b"WORKING", 1)[0])
    assert "DNS verified" in final_screen(data)
    assert json.loads(cache.read_text())["last_background"] == saved["last_background"]
    changed = json.loads(record.read_text())
    changed["content"] = "1.1.1.1"
    record.write_text(json.dumps(changed))
    write("cron", 90, 0)
    run("--scheduled")
    assert json.loads(record.read_text())["content"] == "8.8.8.8"
    verified = cache.read_bytes()
    record.unlink()
    write("cron", 90, 0)
    run("--scheduled", expected=1)
    assert not record.exists()
    assert not json.loads(config.read_text())["success"]
    failed = json.loads(cache.read_text())
    assert failed.pop("failed") == [failed["entries"][0]["id"]]
    assert failed == json.loads(verified)
    changed["content"] = "8.8.8.8"
    record.write_text(json.dumps(changed))
    ip.write_text("1.0.0.1")
    before = config.read_bytes()
    run("--scheduled")
    assert config.read_bytes() == before
    assert json.loads(record.read_text())["content"] == "8.8.8.8"
    # Exercise the native due path with one failed record and two zones.
    # Reusing a zone-local ID must not advance the failed record's time.
    unlock = (b"passphrase > ", PASSWORD + b"\r")
    yes = (b"Confirm [y/N] > ", b"y\r")
    data = terminal(exe, home, [unlock, (MENU, b"a\r"), (b"Hostname > ", b"example.net\r"),
                                 (b"API token > ", b"\r"), yes, DONE])
    assert b"Older builds cannot read multiple names." in data
    assert "last_background" not in json.loads(cache.read_text())
    other = home / "net.json"
    previous = json.loads(cache.read_text())["entries"][0]
    failure = home / "fail-record.json"
    failure.touch()
    ip.write_text("1.1.1.1")
    write("cron", 1, 0)
    run("--scheduled", expected=1)
    assert json.loads(other.read_text())["content"] == "1.1.1.1"
    partial = json.loads(cache.read_text())
    assert "last_background" not in partial
    assert previous in partial["entries"] and partial["failed"] == [previous["id"]]
    assert not json.loads(config.read_text())["success"]
    failure.unlink()
    write("cron", 1, 0)
    run("--scheduled")
    complete = json.loads(cache.read_text())
    assert all(e["ip"] == "1.1.1.1" for e in complete["entries"])
    assert complete["last_background"] and "failed" not in complete
    assert json.loads(config.read_text())["success"]
    print("Scheduled updates preserved partial successes and retried the failed zone.")

    # A supervised process must read both hosts with the same passphrase.
    ip.write_text("1.0.0.1")
    write("off", 1, None)
    env["ELGDDNS_INTERVAL_MINUTES"] = "0"
    run(expected=1)
    env["ELGDDNS_INTERVAL_MINUTES"] = "1"
    child = subprocess.Popen([exe], env=env, stdin=subprocess.DEVNULL,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        wait_for(lambda: all(json.loads(p.read_text())["content"] == "1.0.0.1"
                             for p in (record, other)), 10)
        assert child.poll() is None and worker_active(profile)
        run(expected=1)
    finally:
        child.terminate()
        out, err = child.communicate(timeout=5)
    assert PASSWORD not in out + err and TOKEN not in out + err
    assert not worker_active(profile)
    print("Unattended timer and service scenarios passed.")


def wait_for(condition, timeout):
    until = time.monotonic() + timeout
    while not condition():
        if time.monotonic() >= until:
            raise AssertionError("Timed out waiting for background update")
        time.sleep(0.2)


def exercise_worker(exe, home, real_minute):
    # The fixture disables every native key store. Do not install OS jobs.
    profile = home / ".elglabs" / "elgddns"
    path = profile / "schedule.json"
    record = home / "record.json"
    yes = (b"Confirm [y/N] > ", b"y\r")
    no = (yes[0], b"n\r")
    unlock = (b"passphrase > ", PASSWORD + b"\r")
    minutes = b"Interval in minutes > "
    plan = lambda: json.loads(path.read_text())
    try:
        # S opens Settings, with Timer selected. Set an interval and exit.
        data = terminal(exe, home, [
            (b"Vault passphrase", PASSWORD + b"\r"),
            (b"OVERVIEW", b"s"),
            (b"SETTINGS", b"\ry7\r"),
            (b"OVERVIEW", b"q"),
        ], tui=True)
        assert "Starting the background worker" in final_screen(data.rsplit(b"OVERVIEW", 1)[0])
        assert "Background / 7 min" in final_screen(data)
        assert "Sync continues after you close." in final_screen(data)
        assert plan()["minutes"] == 7 and plan()["mode"] == "worker"
        assert worker_active(profile)
        terminal(exe, home, [unlock, TIMER, yes, (minutes, b"0\r"), no])
        assert plan()["minutes"] == 7 and worker_active(profile)
        # Reject invalid intervals and exercise the upper and lower limits.
        data = terminal(exe, home, [
            unlock, TIMER, yes, (minutes, b"1441\r"), (minutes, b"1440\r")
        ])
        assert b"Invalid." in data and plan()["minutes"] == 1440
        terminal(exe, home, [unlock, TIMER, yes, (minutes, b"1\r")])
        assert plan()["minutes"] == 1 and worker_active(profile)
        terminal(exe, home, [unlock, TIMER, yes, (minutes, b"0\r"), yes])
        wait_for(lambda: not worker_active(profile), 6)
        # Restart from the dashboard and close its window without pressing Q.
        terminal(exe, home, [
            (b"Vault passphrase", PASSWORD + b"\r"),
            (b"OVERVIEW", b"sty\r"),
            (b"OVERVIEW", b""),
        ], tui=True, hangup=True)
        assert plan()["minutes"] == 1 and worker_active(profile)
        if real_minute:
            # The running worker must reload a newly expanded vault and use
            # the right token for each zone, with no timer restart.
            terminal(exe, home, [unlock, (MENU, b"a\r"),
                                  (b"Hostname > ", b"example.net\r"),
                                  (b"API token > ", b"\r"), yes,
                                  (MENU, b"a\r"), (b"Hostname > ", b"vpn.example.org\r"),
                                  (b"API token > ", OTHER_TOKEN + b"\r"), yes, DONE])
            records = [record, home / "net.json", home / "vpn.json"]
            assert worker_active(profile)
            (home / "lookups").write_text("")
            # No terminal is running while the fake WAN address changes.
            assert json.loads(record.read_text())["content"] != "1.1.1.1"
            (home / "ip").write_text("1.1.1.1")
            wait_for(lambda: plan()["success"] is True, 75)
            assert all(json.loads(p.read_text())["content"] == "1.1.1.1" for p in records)
            assert (home / "lookups").read_text() == "A\n"
            # Stay on the same WAN address for another cycle with the UI
            # closed. Both timestamps must advance without another PATCH.
            def cache():
                return json.loads((profile / "state.json").read_text())
            initial = cache()
            stamps = [p.stat().st_mtime_ns for p in records]
            wait_for(lambda: cache()["last_background"] > initial["last_background"], 75)
            second = cache()
            elapsed = second["last_background"] - initial["last_background"]
            assert 55 <= elapsed <= 75, elapsed
            assert len(initial["entries"]) == len(second["entries"]) == 3
            assert all(e["verified"] > initial["last_background"] for e in second["entries"])
            assert [p.stat().st_mtime_ns for p in records] == stamps
            assert (home / "lookups").read_text() == "A\nA\n"
            data = terminal(exe, home, [
                (b"Vault passphrase", PASSWORD + b"\r"),
                (b"OVERVIEW", b"q"),
            ], tui=True)
            screen = final_screen(data)
            assert "Last auto sync" in screen and "DNS verified" in screen
            assert worker_active(profile)
            print(f"Three zones verified again after {elapsed}s without a DNS write.")
            terminal(exe, home, [unlock, (MENU, b"r\r"), (b"Number > ", b"3\r"), yes,
                                 (MENU, b"r\r"), (b"Number > ", b"2\r"), yes, DONE])
        for item in profile.iterdir():
            assert all(value not in item.read_bytes() for value in (TOKEN, OTHER_TOKEN, PASSWORD))
        data = terminal(exe, home, [
            (b"Vault passphrase", PASSWORD + b"\r"),
            (b"OVERVIEW", b"sty0\ry"),
            (b"OVERVIEW", b"q"),
        ], tui=True)
        assert "Stopping the background worker" in final_screen(data.rsplit(b"OVERVIEW", 1)[0])
        assert "Background sync is off." in final_screen(data)
        assert plan()["mode"] == "off"
        wait_for(lambda: not worker_active(profile), 6)
        # Now the CLI can restart it, keep the default with Enter, then stop.
        terminal(exe, home, [unlock, TIMER, yes, (minutes, b"\r")])
        assert worker_active(profile) and plan()["minutes"] == 1
        terminal(exe, home, [unlock, TIMER, yes, (minutes, b"0\r"), yes])
        wait_for(lambda: not worker_active(profile), 6)
        assert plan()["mode"] == "off"
        print("Closed-terminal, interval and stop checks passed.")
    finally:
        if path.exists() and worker_active(profile):
            # A failed assertion must not leave a test process behind.
            path.write_text(json.dumps({"mode": "off", "minutes": 1}))
            wait_for(lambda: not worker_active(profile), 6)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--real-minute", action="store_true", help="Wait for two offline one-minute cycles")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        home = root / "home"
        home.mkdir()
        binary = build(root)
        exercise(binary, home)
        exercise_names(binary, root / 'names')
        exercise_names_tui(binary, root / 'names-tui')
        exercise_input_guards(binary, root / "input")
        exercise_recovery(binary, root / "recovery")
        exercise_two_windows(binary, root / "two-windows")
        exercise_settings(binary, home)
        exercise_worker(binary, home, options.real_minute)
        exercise_headless(binary, home)
