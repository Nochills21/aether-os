#!/usr/bin/env python3
"""Batch B6: AetherOS Rescue offline environment.

Static checks, a bootloader-hook simulation in a temporary directory, and
read-only runs of the rescue script where a POSIX shell is available. No
destructive branch is run here; those are exercised only in a disposable guest.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESCUE = os.path.join(ROOT, "build/live/config/includes.chroot/usr/bin/aether-rescue")
UNIT = os.path.join(ROOT, "build/live/config/includes.chroot/etc/systemd/system/aether-rescue.service")
DROPIN = os.path.join(
    ROOT, "build/live/config/includes.chroot/etc/systemd/system/greetd.service.d/60-aether-rescue.conf"
)
HOOK = os.path.join(ROOT, "build/live/config/hooks/live/0300-aether-rescue.hook.binary")
BRAND = os.path.join(ROOT, "build/live/config/hooks/live/0100-aether-branding.hook.chroot")
BUILD = os.path.join(ROOT, "scripts/build-iso.sh")
BOOT_ASSETS = os.path.join(ROOT, "scripts/check-boot-assets.sh")
CHECK_ISO = os.path.join(ROOT, "scripts/check-iso.sh")
RUN_ALL = os.path.join(ROOT, "tests/run-all.sh")


def read(path):
    with open(path, encoding="utf-8", errors="replace") as handle:
        return handle.read()


def shell():
    for name in ("sh", "bash"):
        found = shutil.which(name)
        if found:
            return found
    return None


class RescueScript(unittest.TestCase):
    def test_script_exists_and_is_posix(self):
        self.assertTrue(os.path.exists(RESCUE), "aether-rescue is missing")
        text = read(RESCUE)
        self.assertTrue(text.startswith("#!/bin/sh\n"), "aether-rescue must use /bin/sh")
        self.assertIn("set -eu", text)
        self.assertNotIn("\r\n", text, "aether-rescue must use LF line endings")

    def test_script_has_required_features(self):
        text = read(RESCUE)
        for needle in (
            "id -u",
            "fsck -n",
            "fsck -y",
            "confirm_typed",
            "grub-install",
            "update-grub",
            "dpkg --configure -a",
            "apt-get -f install",
            "snapper rollback",
            "rsync",
            "aether-doctor",
            "timeout 60 /usr/bin/aether-doctor",
            "journalctl",
            "/run/aether-session.log",
            "systemctl --failed",
            "lsblk",
            "reboot",
            "poweroff",
            "aether.rescue=1",
            "is_live",
            "device_mounted",
            "No action taken",
            "readlink -m --",
            "findmnt -T",
            "mkdir -m 0700 --",
            "umask 077",
            "Backup target must be on a mounted external volume",
            "Choose a new folder under /run, /tmp, /media, /mnt or /run/media",
        ):
            self.assertIn(needle, text, f"aether-rescue is missing: {needle}")
        self.assertNotIn('mkdir -p "$target"', text, "rescue exports must not reuse an existing directory")
        self.assertNotIn("eval ", text, "aether-rescue must not use eval")
        self.assertNotIn("mkfs", text, "aether-rescue must not format disks")

    def test_script_syntax(self):
        sh = shell()
        if not sh:
            self.skipTest("no POSIX shell on this host")
        run = subprocess.run([sh, "-n", RESCUE], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_help_runs_without_root(self):
        sh = shell()
        if not sh:
            self.skipTest("no POSIX shell on this host")
        run = subprocess.run([sh, RESCUE, "--help"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("AetherOS Rescue", run.stdout)
        self.assertIn("--summary", run.stdout)
        self.assertIn("--collect", run.stdout)

    def test_unknown_argument_is_rejected(self):
        sh = shell()
        if not sh:
            self.skipTest("no POSIX shell on this host")
        run = subprocess.run([sh, RESCUE, "--not-a-mode"], capture_output=True, text=True)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("Usage", run.stderr + run.stdout)


class RescueBoot(unittest.TestCase):
    def test_systemd_unit(self):
        text = read(UNIT)
        self.assertIn("ConditionKernelCommandLine=aether.rescue=1", text)
        # A Conflicts=greetd.service line made systemd drop greetd's boot job
        # on the installed system even when this unit's condition was unmet.
        self.assertNotIn("Conflicts=greetd.service", text)
        self.assertIn("Before=greetd.service", text)
        self.assertIn("ExecStart=/usr/bin/aether-rescue --menu", text)
        self.assertIn("TTYPath=/dev/tty1", text)
        self.assertIn("WantedBy=multi-user.target", text)

    def test_greetd_is_skipped_in_rescue_mode(self):
        text = read(DROPIN)
        self.assertIn("ConditionKernelCommandLine=!aether.rescue=1", text)

    def test_branding_enables_rescue_and_keeps_desktop_default(self):
        text = read(BRAND)
        self.assertIn("systemctl enable aether-rescue.service", text)
        self.assertIn("chmod 0755 /usr/bin/aether-rescue", text)
        self.assertIn("systemctl set-default graphical.target", text)
        self.assertIn("systemctl enable greetd.service", text)

    def test_build_iso_installs_rescue(self):
        text = read(BUILD)
        self.assertIn("usr/bin/aether-rescue", text)
        self.assertIn('chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-rescue"', text)
        self.assertIn("[ -x \"$SQ_MNT/usr/bin/aether-rescue\" ]", text)

    def test_bootloader_hook_adds_both_entries_and_is_idempotent(self):
        sh = shell()
        if not sh:
            self.skipTest("no POSIX shell on this host")
        with tempfile.TemporaryDirectory() as tmp:
            os.makedirs(os.path.join(tmp, "isolinux"))
            os.makedirs(os.path.join(tmp, "boot/grub"))
            live_cfg = os.path.join(tmp, "isolinux/live.cfg")
            grub_cfg = os.path.join(tmp, "boot/grub/grub.cfg")
            with open(live_cfg, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(
                    "label live-amd64\n\tmenu label ^Live system (amd64)\n\tmenu default\n"
                    "\tlinux /live/vmlinuz\n\tinitrd /live/initrd.img\n"
                    "\t	append boot=live components username=aether hostname=aether\n"
                )
            with open(grub_cfg, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(
                    'menuentry "Live system (amd64)" --hotkey=l {\n'
                    "\tlinux\t/live/vmlinuz-6.12.117+deb13-amd64 boot=live components username=aether\n"
                    "\tinitrd\t/live/initrd.img-6.12.117+deb13-amd64\n}\n"
                )
            for _ in range(2):
                run = subprocess.run([sh, HOOK], cwd=tmp, capture_output=True, text=True)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            live = read(live_cfg)
            grub = read(grub_cfg)
            self.assertEqual(live.count("label aether-rescue"), 1)
            self.assertEqual(grub.count('menuentry "AetherOS Rescue'), 1)
            self.assertIn("AetherOS Rescue", live)
            self.assertIn("aether.rescue=1", live)
            self.assertIn("live-config.noautologin", live)
            self.assertNotIn("user-password=", live)
            self.assertNotIn("user-password=", grub)
            self.assertIn("AetherOS Rescue", grub)
            self.assertIn("aether.rescue=1", grub)
            self.assertIn("live-config.noautologin", grub)
            self.assertIn("findiso=${iso_path}", grub)
            # Normal boot entries are unchanged.
            self.assertIn("label live-amd64", live)
            self.assertIn("menu default", live)
            self.assertIn('menuentry "Live system (amd64)"', grub)
            self.assertNotIn("aether.rescue=1", live.split("label aether-rescue")[0])
            self.assertNotIn("aether.rescue=1", grub.split("AetherOS Rescue")[0])
            self.assertNotIn("live-config.noautologin", live.split("label aether-rescue")[0])
            self.assertNotIn("live-config.noautologin", grub.split("AetherOS Rescue")[0])

    def test_boot_asset_and_iso_checks_cover_rescue(self):
        assets = read(BOOT_ASSETS)
        for needle in (
            "aether-rescue",
            "aether-rescue.service",
            "60-aether-rescue.conf",
            "0300-aether-rescue.hook.binary",
            "AetherOS Rescue",
            "aether.rescue=1",
        ):
            self.assertIn(needle, assets)
        iso = read(CHECK_ISO)
        for needle in (
            "aether-rescue",
            "aether-rescue.service",
            "60-aether-rescue.conf",
            "AetherOS Rescue",
            "aether.rescue=1",
        ):
            self.assertIn(needle, iso)

    def test_shell_recovery_window_links_to_rescue(self):
        screen = read(os.path.join(ROOT, "shell/src/screens/recovery.rs"))
        self.assertIn("AetherOS Rescue", screen)
        self.assertIn("sudo aether-rescue", screen)
        engine = read(os.path.join(ROOT, "shell/src/recovery.rs"))
        self.assertIn("rescue_tool", engine)
        self.assertIn("/usr/bin/aether-rescue", engine)

    def test_docs_and_gate(self):
        recovery = " ".join(read(os.path.join(ROOT, "docs/AETHER_RECOVERY.md")).split())
        for needle in ("AetherOS Rescue", "aether-rescue", "aether.rescue=1", "typed confirmation"):
            self.assertIn(needle, recovery)
        first_boot = read(os.path.join(ROOT, "docs/FIRST_BOOT_QA.md"))
        self.assertIn("AetherOS Rescue", first_boot)
        self.assertIn("tests/test_rescue.py", read(RUN_ALL))


if __name__ == "__main__":
    unittest.main()
