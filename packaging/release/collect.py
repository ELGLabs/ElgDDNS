"""Validate the complete release set before handing any files to gh."""
import hashlib
from pathlib import Path
import shutil
import sys
import tarfile
import zipfile


def expected_assets():
    # Keep the inventory explicit so dropping a job cannot silently remove a port.
    targets = {
        "x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-unknown-freebsd",
        "mipsel-unknown-linux-gnu", "mips64el-unknown-linux-gnuabi64",
    }
    assets = {"elgddns-x86_64-pc-windows-msvc-dynamic.zip"}
    for arch in ("x86_64", "i686", "aarch64", "arm", "armv5te", "armv7", "powerpc64le", "riscv64gc"):
        abi = {"arm": "eabi", "armv5te": "eabi", "armv7": "eabihf"}.get(arch, "")
        targets.add(f"{arch}-unknown-linux-gnu{abi}")
        assets.add(f"elgddns-{arch}-unknown-linux-musl{abi}-static.tar.gz")
    assets.update(f"elgddns-{target}-dynamic.tar.gz" for target in targets)
    for arch in ("mips-unknown", "mipsel-unknown", "mips64-openwrt"):
        for link in ("static", "dynamic"):
            for suffix in ("", "-lite"):
                assets.add(f"elgddns-{arch}-linux-musl-{link}{suffix}.tar.gz")
    return assets


def validate(path, license_text):
    # Inspect archives without extracting or executing submitted binaries.
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as z:
            if sorted(z.namelist()) != ["LICENSE", "elgddns.exe"] or z.testzip():
                raise ValueError(f"Unexpected ZIP contents in {path}")
            with z.open("elgddns.exe") as exe:
                if exe.read(2) != b"MZ":
                    raise ValueError(f"Missing Windows executable in {path}")
            license_data = z.read("LICENSE")
    else:
        with tarfile.open(path, "r:gz") as archive:
            if sorted(archive.getnames()) != ["LICENSE", "elgddns"] or not all(
                member.isfile() for member in archive
            ):
                raise ValueError(f"Unexpected tar contents in {path}")
            exe = archive.getmember("elgddns")
            if not exe.mode & 0o111 or not exe.size:
                raise ValueError(f"Missing executable in {path}")
            license_data = archive.extractfile("LICENSE").read()
    if license_data.replace(b"\r\n", b"\n") != license_text:
        raise ValueError(f"Incorrect LICENSE in {path}")


def collect(incoming, dist, license_file):
    files = {}
    for path in incoming.glob("*/*"):
        if path.name in files or path.is_symlink() or not path.is_file():
            raise ValueError(f"Duplicate or invalid asset {path}")
        files[path.name] = path
    expected = expected_assets()
    if files.keys() != expected:
        raise ValueError(f"Missing {sorted(expected - files.keys())}, extra {sorted(files.keys() - expected)}")
    dist.mkdir()
    checksums = []
    license_text = license_file.read_bytes().replace(b"\r\n", b"\n")
    for name, source in sorted(files.items()):
        validate(source, license_text)
        asset = dist / name
        shutil.copyfile(source, asset)
        checksums.append(f"{hashlib.sha256(asset.read_bytes()).hexdigest()}  {name}\n")
    (dist / "SHA256SUMS").write_text("".join(checksums), encoding="ascii")
    print(f"Verified {len(files)} release archives")


if __name__ == "__main__":
    collect(Path(sys.argv[1]), Path(sys.argv[2]), Path("LICENSE"))
