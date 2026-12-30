#!/usr/bin/env python3
"""A clean clone must reproduce the boot configuration.

Checks the real git index and a real `git archive HEAD` export:
1. the nine static files under build/live/config/includes.chroot are tracked
   and not ignored;
2. the compiled aether-shell binary is not tracked and stays ignored;
3. the export contains the boot assets and build inputs, and
   scripts/check-boot-assets.sh passes inside it;
4. the committed theme, materials and tokens-spec copies match design/;
5. boot files in the export use LF line endings.
"""

import hashlib
import os
import subprocess
import tarfile
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

REQUIRED_ASSETS = [
    "build/live/config/includes.chroot/etc/aether/materials.toml",
    "build/live/config/includes.chroot/etc/aether/theme.toml",
    "build/live/config/includes.chroot/etc/pam.d/aether-shell",
    "build/live/config/includes.chroot/etc/tmpfiles.d/aether-session.conf",
    "build/live/config/includes.chroot/etc/xdg/autostart/aether-shell.desktop",
    "build/live/config/includes.chroot/usr/bin/aether-doctor",
    "build/live/config/includes.chroot/usr/bin/aether-session",
    "build/live/config/includes.chroot/usr/share/applications/aether-shell.desktop",
    "build/live/config/includes.chroot/usr/share/doc/aetheros/tokens-spec.md",
]
COMPILED_SHELL = "build/live/config/includes.chroot/usr/bin/aether-shell"
DESIGN_COPIES = {
    "build/live/config/includes.chroot/etc/aether/materials.toml": "design/materials.toml",
    "build/live/config/includes.chroot/etc/aether/theme.toml": "design/theme.toml",
    "build/live/config/includes.chroot/usr/share/doc/aetheros/tokens-spec.md": "design/tokens-spec.md",
}
BUILD_INPUTS = [
    "build/live/auto/config",
    "build/live/config/hooks/live/0100-aether-branding.hook.chroot",
    "build/live/config/hooks/live/0200-aether-defaults.hook.chroot",
    "build/live/config/hooks/live/0400-aether-persistence.hook.binary",
    "build/live/config/hooks/live/0500-aether-boot-branding.hook.binary",
    "build/live/config/bootloaders/splash.svg",
    "build/live/config/includes.chroot/usr/bin/aether-installer",
    "build/live/config/includes.chroot/usr/bin/aether-installer-launcher",
    "build/live/config/includes.chroot/usr/lib/aether/calamares-post.sh",
    "build/live/config/includes.chroot/etc/calamares/settings.conf",
    "build/live/config/package-lists/aether-core.list.chroot",
    "build/live/config/package-lists/aether-desktop.list.chroot",
    "design/materials.toml",
    "design/theme.toml",
    "design/tokens-spec.md",
    "scripts/bootstrap-debian.sh",
    "scripts/build-iso.sh",
    "scripts/check-boot-assets.sh",
    "scripts/check-iso.sh",
    "scripts/lint-design.sh",
    "scripts/vm-run.sh",
    "shell/Cargo.lock",
    "shell/Cargo.toml",
    "shell/src/main.rs",
    "shell/src/lib.rs",
    "shell/src/backlight.rs",
    "shell/src/night_light.rs",
    "build/live/config/includes.chroot/usr/lib/aether/shell-loop",
    "tests/run-all.sh",
]
BOOT_TEXT_FILES = REQUIRED_ASSETS + [
    "build/live/auto/config",
    "build/live/config/hooks/live/0100-aether-branding.hook.chroot",
    "build/live/config/hooks/live/0200-aether-defaults.hook.chroot",
    "build/live/config/hooks/live/0400-aether-persistence.hook.binary",
    "build/live/config/hooks/live/0500-aether-boot-branding.hook.binary",
    "build/live/config/bootloaders/splash.svg",
    "build/live/config/includes.chroot/usr/bin/aether-installer",
    "build/live/config/includes.chroot/usr/bin/aether-installer-launcher",
    "build/live/config/includes.chroot/usr/lib/aether/calamares-post.sh",
    "build/live/config/includes.chroot/etc/calamares/settings.conf",
    "build/live/config/package-lists/aether-core.list.chroot",
    "build/live/config/package-lists/aether-desktop.list.chroot",
    "scripts/bootstrap-debian.sh",
    "scripts/build-iso.sh",
    "scripts/check-boot-assets.sh",
]


def git(*args):
    return subprocess.run(
        ["git", "-C", ROOT, *args], capture_output=True, text=True, timeout=120
    )


class CleanCloneBootAssets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.tmp.cleanup)
        archive_path = os.path.join(cls.tmp.name, "head.tar")
        proc = subprocess.run(
            ["git", "-C", ROOT, "archive", "--format=tar", "-o", archive_path, "HEAD"],
            capture_output=True,
            text=True,
            timeout=120,
        )
        if proc.returncode != 0:
            raise AssertionError("git archive HEAD failed: " + proc.stderr.strip())
        cls.export = os.path.join(cls.tmp.name, "tree")
        os.makedirs(cls.export)
        with tarfile.open(archive_path) as tar:
            try:
                tar.extractall(cls.export, filter="data")
            except TypeError:
                tar.extractall(cls.export)

    def test_required_assets_are_tracked_and_not_ignored(self):
        proc = git("ls-files")
        self.assertEqual(proc.returncode, 0, proc.stderr.strip())
        tracked = set(proc.stdout.splitlines())
        for rel in REQUIRED_ASSETS:
            self.assertIn(rel, tracked, f"{rel} is not tracked")
            ignored = git("check-ignore", "-q", "--", rel)
            self.assertEqual(
                ignored.returncode,
                1,
                f"{rel} is ignored or git check-ignore failed: {ignored.stderr.strip()}",
            )

    def test_compiled_shell_is_not_tracked_and_stays_ignored(self):
        tracked = git("ls-files", "--error-unmatch", "--", COMPILED_SHELL)
        self.assertNotEqual(tracked.returncode, 0, "compiled aether-shell must not be tracked")
        ignored = git("check-ignore", "-q", "--", COMPILED_SHELL)
        self.assertEqual(ignored.returncode, 0, "compiled aether-shell must stay ignored")

    def test_clean_export_contains_boot_assets_and_build_inputs(self):
        for rel in REQUIRED_ASSETS + BUILD_INPUTS:
            self.assertTrue(
                os.path.isfile(os.path.join(self.export, rel)),
                f"{rel} is missing from git archive HEAD",
            )
        self.assertFalse(
            os.path.exists(os.path.join(self.export, COMPILED_SHELL)),
            "compiled aether-shell must not be committed",
        )

    def test_committed_boot_config_copies_match_design(self):
        for copy_rel, design_rel in DESIGN_COPIES.items():
            with open(os.path.join(self.export, copy_rel), "rb") as handle:
                copy_bytes = handle.read()
            with open(os.path.join(self.export, design_rel), "rb") as handle:
                design_bytes = handle.read()
            self.assertEqual(
                hashlib.sha256(copy_bytes).hexdigest(),
                hashlib.sha256(design_bytes).hexdigest(),
                f"{copy_rel} does not match {design_rel}",
            )

    def test_boot_files_in_clean_export_are_lf(self):
        for rel in BOOT_TEXT_FILES:
            with open(os.path.join(self.export, rel), "rb") as handle:
                data = handle.read()
            self.assertNotIn(b"\r\n", data, f"{rel} has CRLF in a clean clone")

    def test_session_starts_and_verifies_real_audio_services(self):
        session = os.path.join(
            self.export,
            "build/live/config/includes.chroot/usr/bin/aether-session",
        )
        with open(session, encoding="utf-8") as handle:
            text = handle.read()
        for required in (
            "systemctl --user start pipewire.socket pipewire-pulse.socket wireplumber.service",
            "pactl info",
            "audio ready:",
            "PipeWire Pulse interface did not answer",
        ):
            self.assertIn(required, text)
        self.assertNotIn("pactl set-sink-volume", text)

    def test_brightness_and_night_light_backends_are_in_the_clean_export(self):
        backlight = os.path.join(self.export, "shell/src/backlight.rs")
        night_light = os.path.join(self.export, "shell/src/night_light.rs")
        with open(backlight, encoding="utf-8") as handle:
            backlight_text = handle.read()
        with open(night_light, encoding="utf-8") as handle:
            night_text = handle.read()
        for required in (
            "discover_writable_with",
            "set_percent_with",
            "parse_brightnessctl_percent",
        ):
            self.assertIn(required, backlight_text)
        for required in (
            "gammastep",
            "wlroots gamma-control protocol",
            "pub fn check",
            "pid_file_path",
        ):
            self.assertIn(required, night_text)

    def test_neritium_release_is_pinned_and_verified_before_staging(self):
        build = os.path.join(self.export, "scripts/build-iso.sh")
        check = os.path.join(self.export, "scripts/check-iso.sh")
        with open(build, encoding="utf-8") as handle:
            build_text = handle.read()
        with open(check, encoding="utf-8") as handle:
            check_text = handle.read()
        self.assertIn("packages.chroot", build_text)
        self.assertIn("filesystem.packages packages.chroot includes.chroot build", build_text)
        for required in (
            'NERITIUM_VERSION="1.2.29"',
            'NERITIUM_FILE="Neritium-${NERITIUM_VERSION}.deb"',
            "5743d0599a81e01d5bc5c99342281654da5a09dd7ec22463401eb0c4c01dc0a0",
            "sha256sum --check",
            "dpkg-deb --field",
            "config/packages.chroot",
        ):
            self.assertIn(required, build_text)
        for required in (
            "neritium-package.info",
            "install ok installed",
            "verified package manifest is missing",
        ):
            # The build may use a different live-build path, but the checker
            # must fail closed whenever the package manifest is absent.
            if required == "Neritium: the verified package manifest is missing":
                self.assertIn("verified package manifest is missing", check_text)
            else:
                self.assertIn(required, check_text)

    def test_check_boot_assets_passes_in_clean_export(self):
        proc = subprocess.run(
            ["bash", "scripts/check-boot-assets.sh"],
            cwd=self.export,
            capture_output=True,
            text=True,
            timeout=120,
        )
        self.assertEqual(
            proc.returncode,
            0,
            "check-boot-assets.sh failed in the clean export:\n"
            + proc.stdout[-2000:]
            + proc.stderr[-1000:],
        )
        self.assertRegex(proc.stdout, r"boot-assets: \d+ passed, 0 failed")


if __name__ == "__main__":
    unittest.main(verbosity=2)
