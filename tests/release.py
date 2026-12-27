"""Offline packaging and publication checks. No GitHub credentials required."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "packaging/release"
collector = runpy.run_path(str(SCRIPTS / "collect.py"))
LICENSE = ROOT / "LICENSE"


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.incoming = self.root / "incoming"
        self.dist = self.root / "dist"
        self.inputs = self.incoming / "packages-test"
        self.inputs.mkdir(parents=True)

    def archives(self):
        names = collector["expected_assets"]()
        self.assertEqual(len(names), 34)
        self.assertEqual(sum("-static" in name for name in names), 14)
        for name in names:
            path = self.inputs / name
            if name.endswith(".zip"):
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr("elgddns.exe", b"MZfixture")
                    z.write(LICENSE, "LICENSE")
            else:
                with tarfile.open(path, "w:gz") as archive:
                    member = tarfile.TarInfo("elgddns")
                    member.size, member.mode = 3, 0o755
                    archive.addfile(member, io.BytesIO(b"bin"))
                    archive.add(LICENSE, "LICENSE")
        return names

    def collect(self):
        collector["collect"](self.incoming, self.dist, LICENSE)

    def test_complete_release(self):
        names = self.archives()
        self.collect()
        sums = (self.dist / "SHA256SUMS").read_text().splitlines()
        self.assertEqual(len(sums), len(names))
        for name, line in zip(sorted(names), sums):
            digest = hashlib.sha256((self.dist / name).read_bytes()).hexdigest()
            self.assertEqual(line, f"{digest}  {name}")

    def test_partial_duplicate_and_bad_packages(self):
        self.archives()
        (self.incoming / "packages-other").mkdir()
        item = next(self.inputs.glob("*.zip"))
        duplicate = self.incoming / "packages-other" / item.name
        duplicate.write_bytes(item.read_bytes())
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            self.collect()
        duplicate.unlink()
        item.unlink()
        with self.assertRaisesRegex(ValueError, "Missing"):
            self.collect()
        with zipfile.ZipFile(item, "w") as z:
            z.writestr("elgddns.exe", b"MZfixture")
        with self.assertRaisesRegex(ValueError, "ZIP"):
            self.collect()
        self.assertFalse((self.dist / "SHA256SUMS").exists())

    def publish(self, case, created=True, deleted=False, ref="refs/tags/releases/v1"):
        self.dist.mkdir(exist_ok=True)
        sample = self.dist / "fixture.tar.gz"
        sample.write_bytes(b"fixture")
        digest = hashlib.sha256(sample.read_bytes()).hexdigest()
        (self.dist / "SHA256SUMS").write_text(f"{digest}  {sample.name}\n")
        if case == "corrupt":
            sample.write_bytes(b"changed")
        event = self.root / "event.json"
        event.write_text(json.dumps(dict(created=created, deleted=deleted)))
        log = self.root / "calls"
        log.write_text("")
        gh = self.root / "gh"
        gh.write_text("""#!/usr/bin/env bash
set -eu
echo "$*" >>calls
case "$1 $2" in
  'api repos/test/project/git/ref/tags/releases/v1')
    if [[ $CASE == moved || ( $CASE == race && -f draft ) ]]; then
        echo 'commit wrong'
    elif [[ $CASE == signed ]]; then
        echo 'tag object'
    else
        echo 'commit tested'
    fi ;;
  'api repos/test/project/git/tags/object') echo 'commit tested' ;;
  'api --paginate') if [[ $CASE == existing ]]; then echo 'releases/v1'; fi ;;
  'release create') touch draft ;;
  'release edit') test -f draft ;;
  *) exit 5 ;;
esac
""")
        gh.chmod(0o755)
        env = dict(PATH=f"{self.root}:{os.environ['PATH']}", CASE=case,
                   GITHUB_EVENT_NAME="push", GITHUB_EVENT_PATH=str(event),
                   GITHUB_REPOSITORY="test/project", GITHUB_REF=ref,
                   GITHUB_REF_NAME="releases/v1", RELEASE_COMMIT="tested")
        result = subprocess.run(["bash", SCRIPTS / "publish.sh"], env=env,
                                cwd=self.root, text=True, capture_output=True)
        return result.returncode, log.read_text()

    def test_only_a_new_tag_can_publish(self):
        for options in (dict(created=False), dict(deleted=True), dict(ref="refs/heads/main")):
            code, calls = self.publish("skip", **options)
            self.assertNotEqual(code, 0)
            self.assertEqual(calls, "")
        for case in ("moved", "corrupt", "existing"):
            code, calls = self.publish(case)
            self.assertEqual(code == 0, case == "existing")
            self.assertNotIn("release create", calls)
            self.assertNotIn("release edit", calls)

    def test_draft_never_publishes_after_tag_moves(self):
        code, calls = self.publish("race")
        self.assertNotEqual(code, 0)
        self.assertIn("release create", calls)
        self.assertNotIn("release edit", calls)

    def test_lightweight_and_annotated_tags(self):
        for case in ("lightweight", "signed"):
            code, calls = self.publish(case)
            self.assertEqual(code, 0, calls)
            self.assertIn("--verify-tag --draft", calls)
            self.assertIn("dist/SHA256SUMS", calls)
            self.assertEqual(calls.count("git/ref/tags/releases/v1"), 2)
            self.assertIn("release edit", calls)
            self.assertIn("--draft=false", calls)
            if case == "signed":
                self.assertEqual(calls.count("git/tags/object"), 2)


if __name__ == "__main__":
    unittest.main()
