"""Exercise the Rust CLI and TUI offline in a disposable source tree."""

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
PASSWORD = b"a-local-passphrase"
WIDTH, HEIGHT = 105, 27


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
    end = src.index("    pub fn seal<", start)
    src = src[:start] + "    pub fn cache_for_boot(&self) -> bool { false }\n" + src[end:]
    vault.write_text(src)
    target = directory / "build"
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--target-dir", str(target)],
        cwd=directory, check=True,
    )
    return target / "release/elglabs"


def terminal(exe, home, steps, tui=False, expected=0):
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
            while prompt not in data[start:]:
                if time.monotonic() > until:
                    raise RuntimeError(f"Timed out waiting for {prompt!r}")
                if not select.select([fd], [], [], 0.2)[0]:
                    continue
                chunk = os.read(fd, 10000)
                assert chunk, "Unexpected terminal exit"
                data += chunk
            os.write(fd, answer)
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
        assert TOKEN not in data and PASSWORD not in data
        return data
    finally:
        if status is None:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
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
        assert TOKEN not in item.read_bytes() and PASSWORD not in item.read_bytes()
    assert json.loads(record.read_text())["content"] == "1.1.1.1"

    stamp = (profile / "state.json").stat().st_mtime_ns
    data = terminal(exe, home, [unlock, no])
    assert b"Unchanged" in data
    assert (profile / "state.json").stat().st_mtime_ns == stamp

    ip.write_text("1.0.0.1")
    data = terminal(exe, home, [unlock, no])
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
    assert "Last verified" in screen and "A  Verified" in screen
    assert data.count(b"\x1b[?1006h") == 2
    assert data.count(b"\x1b[?1006l") == 2
    assert data.index(b"WORKING") < data.index(b"HD pixels") < data.index(b"Verified")
    assert b"\x1b[?1004l" in data and b"\x1b[?2004l" in data
    assert b"\x1b[?1049l" in data
    print("Offline CLI and TUI scenarios passed.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        home = root / "home"
        home.mkdir()
        exercise(build(root), home)
