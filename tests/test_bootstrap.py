#!/usr/bin/env python3
"""Drive the real package resolution in scripts/bootstrap-debian.sh.

The script's main body is source-guarded, so this test sources the shipped
file and calls its plan_packages() with a stub apt-cache first on PATH. A
missing required name must be warned about while the other required names
still reach the install set, and the call must still return 0. Missing
optional and dev names warn and are skipped.

Nothing is installed and nothing outside a temp directory is written.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join(ROOT, "scripts", "bootstrap-debian.sh")
# Unqualified "bash" can resolve to the WSL launcher on Windows, which cannot
# read Windows paths. Run the bash that is first on PATH (Git Bash or /bin/bash).
BASH = shutil.which("bash") or "bash"

# Stub apt-cache: three names are "not in the index", everything else is.
STUB = """#!/usr/bin/env bash
case "$2" in
    just|syslinux-efi|libssl-dev) exit 1 ;;
    *) exit 0 ;;
esac
"""

DRIVER = """#!/usr/bin/env bash
set -euo pipefail
stub_dir="$2"
cd "$stub_dir"
PATH="$(pwd):$PATH"
export PATH
source "$1"
if plan_packages "${3:-apt}"; then status=0; else status=$?; fi
printf 'DECLARED_REQUIRED=%s\\n' "${#APT_REQUIRED[@]}"
printf 'DECLARED_OPTIONAL=%s\\n' "${#APT_OPTIONAL[@]}"
printf 'DECLARED_DEV=%s\\n' "${#APT_DEV[@]}"
printf 'INSTALL_REQUIRED=%s\\n' "${INSTALL_REQUIRED[*]}"
printf 'MISSING_REQUIRED=%s\\n' "${MISSING_REQUIRED[*]}"
printf 'INSTALL_OPTIONAL=%s\\n' "${INSTALL_OPTIONAL[*]}"
printf 'MISSING_OPTIONAL=%s\\n' "${MISSING_OPTIONAL[*]}"
printf 'INSTALL_DEV=%s\\n' "${INSTALL_DEV[*]}"
printf 'MISSING_DEV=%s\\n' "${MISSING_DEV[*]}"
printf 'PLAN_STATUS=%d\\n' "$status"
exit "$status"
"""


class BootstrapResolutionTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.bindir = os.path.join(self.tmp.name, "bin")
        os.makedirs(self.bindir)
        self._write(os.path.join(self.bindir, "apt-cache"), STUB)
        self.driver = self._write(
            os.path.join(self.tmp.name, "driver.sh"), DRIVER
        )

    def _write(self, path, text):
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        os.chmod(path, 0o755)
        return path

    def plan(self, flavour="apt"):
        proc = subprocess.run(
            [
                BASH,
                self.driver.replace("\\", "/"),
                SCRIPT.replace("\\", "/"),
                self.bindir.replace("\\", "/"),
                flavour,
            ],
            capture_output=True,
            text=True,
            timeout=120,
        )
        values = {}
        for line in proc.stdout.splitlines():
            key, sep, value = line.partition("=")
            if sep:
                values[key] = value
        return proc, values

    def test_missing_names_do_not_abort_the_plan(self):
        proc, out = self.plan()
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("PLAN_STATUS"), "0")

        installed = out["INSTALL_REQUIRED"].split()
        missing = out["MISSING_REQUIRED"].split()
        self.assertEqual(missing, ["just"], out)
        self.assertNotIn("just", installed)

        for name in ("live-build", "debootstrap", "xorriso", "qemu-system-x86",
                     "cargo", "rustc"):
            self.assertIn(name, installed)

        # Every required name is either installed or reported, none dropped.
        self.assertEqual(
            len(installed) + len(missing),
            int(out["DECLARED_REQUIRED"]) + 2,  # + cargo, rustc
        )

        # Optional and dev misses are skipped, and the rest still resolve.
        self.assertEqual(out["INSTALL_OPTIONAL"].split(), ["qemu-system-gui"])
        self.assertEqual(out["MISSING_OPTIONAL"].split(), ["syslinux-efi"])
        self.assertIn("libseat-dev", out["INSTALL_DEV"].split())
        self.assertEqual(out["MISSING_DEV"].split(), ["libssl-dev"])

        # Each miss is named in a warning.
        self.assertIn("required names not in the apt index: just", proc.stderr)
        self.assertIn("optional names not in the apt index: syslinux-efi", proc.stderr)
        self.assertIn("dev names not in the apt index: libssl-dev", proc.stderr)

    def test_rustup_flavour_drops_archive_rust(self):
        proc, out = self.plan("rustup")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        installed = out["INSTALL_REQUIRED"].split()
        self.assertNotIn("cargo", installed)
        self.assertNotIn("rustc", installed)
        self.assertEqual(
            len(installed) + len(out["MISSING_REQUIRED"].split()),
            int(out["DECLARED_REQUIRED"]),
        )


if __name__ == "__main__":
    unittest.main()
