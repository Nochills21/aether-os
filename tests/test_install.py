#!/usr/bin/env python3
"""Batch B8 installer, persistence, Calamares and recovery-entry checks.

Static checks plus the text installer's built-in self-test and a simulation of
the binary boot hooks on sample bootloader configs. These do not boot an ISO;
QEMU results are recorded in MISSION_LOG.md.
"""

import os
import re
import shutil
import subprocess
import tempfile
import unittest


ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIVE = os.path.join(ROOT, "build", "live")
INCLUDES = os.path.join(LIVE, "config", "includes.chroot")
INSTALLER = os.path.join(INCLUDES, "usr/bin/aether-installer")
LAUNCHER = os.path.join(INCLUDES, "usr/bin/aether-installer-launcher")
INSTALLER_DESKTOP = os.path.join(INCLUDES, "usr/share/applications/aether-installer.desktop")
CAL_POST = os.path.join(INCLUDES, "usr/lib/aether/calamares-post.sh")
CAL = os.path.join(INCLUDES, "etc/calamares")
PERSIST_HOOK = os.path.join(LIVE, "config/hooks/live/0400-aether-persistence.hook.binary")
RESCUE_HOOK = os.path.join(LIVE, "config/hooks/live/0300-aether-rescue.hook.binary")
AUTO_CONFIG = os.path.join(LIVE, "auto/config")
CORE_LIST = os.path.join(LIVE, "config/package-lists/aether-core.list.chroot")
DESKTOP_LIST = os.path.join(LIVE, "config/package-lists/aether-desktop.list.chroot")


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def bash_available():
    return shutil.which("bash") is not None


class InstallerAssets(unittest.TestCase):
    def test_installer_and_launcher_are_present_and_executable(self):
        for path in (INSTALLER, LAUNCHER, CAL_POST, PERSIST_HOOK, RESCUE_HOOK):
            self.assertTrue(os.path.isfile(path), f"missing {path}")
            self.assertTrue(os.access(path, os.X_OK), f"not executable: {path}")
        self.assertIn("Name=Install AetherOS", read(INSTALLER_DESKTOP))
        self.assertIn("Exec=/usr/bin/aether-installer-launcher", read(INSTALLER_DESKTOP))

    def test_live_build_no_longer_forces_live_only_installer_setting(self):
        config = read(AUTO_CONFIG)
        self.assertNotIn("--debian-installer none", config)
        core = read(CORE_LIST)
        desktop = read(DESKTOP_LIST)
        for pkg in ("squashfs-tools", "grub-pc-bin", "pkexec", "cryptsetup-initramfs"):
            self.assertIn(pkg, core.splitlines(), f"{pkg} missing from core list")
        for pkg in ("calamares", "qml-module-qtquick2", "qml-module-qtquick-window2"):
            self.assertIn(pkg, desktop.splitlines(), f"{pkg} missing from desktop list")

    def test_installer_safety_and_account_rules_are_in_the_script(self):
        script = read(INSTALLER)
        for needle in (
            "--erase-disk",
            "--encrypt",
            "--passphrase-file",
            "--password-file",
            "luksFormat --type luks2",
            "unsquashfs",
            "ERASE $DISK",
            "visudo -cf",
            "useradd -m -s /bin/bash",
            "chpasswd",
            "passwd -l root",
            'command = "/usr/lib/aether/greeter"',
            "AetherOS Rescue (no desktop)",
            "console=ttyS0,115200",
            "filesystem.squashfs",
            "grub-install --target=x86_64-efi",
            "grub-install --target=i386-pc",
            "mkpart bios_grub 1 2",
            "set 1 bios_grub on",
            "graphical.target.wants/greetd.service",
            "rm -f \"$TARGET/etc/systemd/system/greetd.service.d/50-aether.conf\"",
            "rm -f \"$TARGET/etc/debian_chroot\"",
            "chmod 600",
            "refusing to erase the live medium disk",
        ):
            self.assertIn(needle, script, f"installer missing: {needle}")
        self.assertNotIn("NOPASSWD: ALL", script)
        self.assertIsNone(re.search(r"(^|\s)eval(\s|$)", script), "installer must not use eval")
        self.assertIn("010-live-user", script)

    def test_installer_self_test_passes(self):
        self.assertTrue(bash_available(), "bash is required for the installer self-test")
        result = subprocess.run(
            ["bash", "build/live/config/includes.chroot/usr/bin/aether-installer", "--self-test"],
            cwd=ROOT, capture_output=True, text=True, timeout=120,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertRegex(result.stdout, r"self-test: (\d+) passed, 0 failed")

    def test_calamares_config_matches_aetheros_layout(self):
        settings = read(os.path.join(CAL, "settings.conf"))
        self.assertIn("branding: aetheros", settings)
        for module in ("partition", "mount", "unpackfs", "users", "bootloader", "packages", "shellprocess", "umount"):
            self.assertIn(module, settings.splitlines().__str__(), f"module missing from sequence: {module}")
        # Debian's calamares package ships no bootloader-config module (it
        # lives in calamares-settings-debian), and naming a missing module
        # stops Calamares before its first page. GRUB for EFI is already in
        # the image, so the bootloader module needs nothing installed first.
        self.assertNotIn("bootloader-config", settings)
        branding = os.path.join(CAL, "branding/aetheros/branding.desc")
        self.assertIn("productName:         AetherOS", read(branding))
        for image in ("aether-logo.png", "welcome.png"):
            self.assertTrue(os.path.isfile(os.path.join(CAL, "branding/aetheros", image)), image)
        unpack = read(os.path.join(CAL, "modules/unpackfs.conf"))
        self.assertIn("/run/live/medium/live/filesystem.squashfs", unpack)
        partition = read(os.path.join(CAL, "modules/partition.conf"))
        for needle in (
            "enableLuksAutomatedPartitioning: true",
            "allowManualPartitioning: true",
            "luksGeneration: luks2",
            'defaultFileSystemType: "ext4"',
            'mountPoint:      "/boot/efi"',
        ):
            self.assertIn(needle, partition)
        users = read(os.path.join(CAL, "modules/users.conf"))
        self.assertIn("minLength: 8", users)
        self.assertIn("setRootPassword: false", users)
        default_groups = users.split("defaultGroups:", 1)[1].split("sudoersGroup:", 1)[0]
        self.assertNotRegex(default_groups, r"(?m)^\\s*-\\s*input\\s*$")
        # The installed account must use the active-seat ACL path, not global
        # input-group access that can expose other sessions' keyboard devices.
        # The live image creates a locked aether account before Calamares.
        # The users module later calls useradd, so that name must be reserved.
        user_settings = users.split("user:", 1)[1].split("userGroup:", 1)[0]
        self.assertIn("forbidden_names:", user_settings)
        self.assertRegex(user_settings, r"(?m)^\s*- aether\s*$")
        live_hook = read(os.path.join(LIVE, "config/hooks/live/0100-aether-branding.hook.chroot"))
        self.assertIn('LIVE_USER="${LIVE_USER:-aether}"', live_hook)
        post = read(CAL_POST)
        self.assertIn('[ "$USER_NAME" != "aether" ]', post)
        packages = read(os.path.join(CAL, "modules/packages.conf"))
        for live_pkg in ("live-boot", "live-config", "live-tools", "calamares-settings-debian"):
            self.assertIn(f"'{live_pkg}'", packages)
        post = read(CAL_POST)
        self.assertIn('command = "/usr/lib/aether/greeter"', post)
        greeter = read(os.path.join(ROOT, "build/live/config/includes.chroot/usr/lib/aether/greeter"))
        self.assertIn("--greeter", greeter)
        self.assertIn("exec /usr/sbin/agreety --cmd /usr/bin/aether-session", greeter)
        self.assertIn("AetherOS Rescue", post)
        self.assertIn("010-live-user", post)
        for mod in ("welcome.conf", "locale.conf", "keyboard.conf", "fstab.conf", "finished.conf"):
            self.assertTrue(os.path.isfile(os.path.join(CAL, "modules", mod)), mod)

    def test_install_root_has_desktop_and_welcome_entries(self):
        app = read(os.path.join(ROOT, "shell/src/app.rs"))
        welcome = read(os.path.join(ROOT, "shell/src/screens/welcome.rs"))
        self.assertIn("InstallAetherOS", app)
        self.assertIn('"sudo /usr/bin/aether-installer"', app)
        self.assertIn('("install", "Install AetherOS"', app)
        self.assertIn('"Install AetherOS"', welcome)
        self.assertNotIn('card.bottom() - 56.0', welcome)
        launcher = read(LAUNCHER)
        self.assertIn("/usr/bin/calamares", launcher)
        self.assertIn("/run/live/medium", launcher)

    def test_recovery_and_encryption_docs_are_honest(self):
        install = read(os.path.join(ROOT, "docs/INSTALL.md"))
        for needle in (
            "persistence.conf",
            "persistence-label=persistence",
            "/ union",
            "AetherOS (persistent)",
            "LUKS2",
            "no recovery key",
            "AetherOS Rescue (no desktop)",
            "PLANNED and not implemented",
            "NOT TESTED",
            "physical installs",
        ):
            self.assertIn(needle, install, f"docs/INSTALL.md missing: {needle}")
        adr = read(os.path.join(ROOT, "docs/ADR.md"))
        self.assertIn("ADR-0017", adr)
        self.assertIn("Calamares 3.3.14", adr)
        self.assertIn("aether-installer", adr)
        recovery = read(os.path.join(ROOT, "docs/AETHER_RECOVERY.md"))
        self.assertIn("Batch B8", recovery)


class PersistenceHook(unittest.TestCase):
    SAMPLE_SYSLINUX = (
        "label live-amd64\n"
        "\tmenu label ^Live system (amd64)\n"
        "\tlinux /live/vmlinuz\n"
        "\tappend boot=live components username=aether\n"
    )
    SAMPLE_GRUB = (
        "menuentry \"Live system (amd64)\" {\n"
        "\tlinux\t/live/vmlinuz-6.12.117+deb13-amd64 boot=live components findiso=${iso_path}\n"
        "\tinitrd\t/live/initrd.img-6.12.117+deb13-amd64\n"
        "}\n"
    )

    def run_hook(self, hook):
        if not bash_available():
            self.skipTest("bash is required to run the binary hook")
        with tempfile.TemporaryDirectory() as tmp:
            os.makedirs(os.path.join(tmp, "isolinux"))
            os.makedirs(os.path.join(tmp, "boot", "grub"))
            live_cfg = os.path.join(tmp, "isolinux", "live.cfg")
            grub_cfg = os.path.join(tmp, "boot", "grub", "grub.cfg")
            with open(live_cfg, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(self.SAMPLE_SYSLINUX)
            with open(grub_cfg, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(self.SAMPLE_GRUB)
            for attempt in (1, 2):
                result = subprocess.run(
                    ["sh", os.path.abspath(hook)], cwd=tmp, capture_output=True, text=True, timeout=60
                )
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            return read(live_cfg), read(grub_cfg)

    def test_persistence_hook_adds_both_entries_once(self):
        live_cfg, grub_cfg = self.run_hook(PERSIST_HOOK)
        self.assertEqual(live_cfg.count("label aether-persistent"), 1)
        self.assertEqual(grub_cfg.count('menuentry "AetherOS (persistent)"'), 1)
        self.assertEqual(live_cfg.count("menu label ^AetherOS (persistent)"), 1)
        self.assertIn("persistence-label=persistence", live_cfg)
        self.assertIn("persistence-label=persistence", grub_cfg)
        self.assertIn("boot=live components username=aether", live_cfg)
        self.assertNotIn("user-password=", live_cfg)
        self.assertNotIn("user-password=", grub_cfg)
        self.assertIn("label live-amd64", live_cfg)
        self.assertNotIn("\\t", live_cfg, "syslinux entry contains a literal backslash-t")
        self.assertNotIn("\\t", grub_cfg, "GRUB entry contains a literal backslash-t")
        self.assertRegex(live_cfg, r"\n\tmenu label \^AetherOS \(persistent\)")
        self.assertRegex(grub_cfg, r"\n\tlinux\t/live/vmlinuz")
        self.assertIn("Live system (amd64)", grub_cfg)
        self.assertEqual(grub_cfg.count("menuentry"), 2)

    def test_persistence_hook_has_no_literal_tab_escapes(self):
        self.assertNotIn(chr(92) + "t", read(PERSIST_HOOK))

    def test_rescue_hook_still_adds_rescue_entry_once(self):
        live_cfg, grub_cfg = self.run_hook(RESCUE_HOOK)
        self.assertEqual(live_cfg.count("label aether-rescue"), 1)
        self.assertEqual(grub_cfg.count('menuentry "AetherOS Rescue (no desktop)"'), 1)
        self.assertIn("aether.rescue=1", live_cfg)
        self.assertIn("aether.rescue=1", grub_cfg)
        self.assertIn("live-config.noautologin", grub_cfg)
        self.assertNotIn("user-password=", live_cfg)
        self.assertNotIn("user-password=", grub_cfg)


class QaInstallScript(unittest.TestCase):
    def test_qa_install_script_exists_and_covers_matrix(self):
        path = os.path.join(ROOT, "scripts/qa-install.sh")
        self.assertTrue(os.path.isfile(path), "scripts/qa-install.sh is missing")
        script = read(path)
        for needle in (
            "OVMF",
            "aether-installer --auto",
            "--erase-disk",
            "--encrypt",
            "passphrase",
            "AetherOS Rescue",
            "persistence",
            "check-iso.sh",
            "QEMU",
        ):
            self.assertIn(needle, script, f"qa-install.sh missing: {needle}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
