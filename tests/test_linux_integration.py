#!/usr/bin/env python3
"""Batch B4: check the Linux integration map, fixtures and self-tests.

Runs the shell's `--test-health` and `--test-integration` self-tests (both use
fixtures and a scripted runner, so no real service is touched) and checks that
the integration document, fixtures and probe script exist and stay honest.
"""

import os
import re
import subprocess
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(
    ROOT,
    "shell",
    "target",
    "release",
    "aether-shell.exe" if os.name == "nt" else "aether-shell",
)

FIXTURES = [
    "proc_stat.txt",
    "proc_meminfo.txt",
    "proc_loadavg.txt",
    "df_kP.txt",
    "hwmon_coretemp_name.txt",
    "hwmon_coretemp_temp1_label.txt",
    "hwmon_coretemp_temp1_input.txt",
    "power_supply_BAT0_capacity.txt",
    "power_supply_BAT0_status.txt",
    "drm_card0_driver.txt",
    "net_eth0_operstate.txt",
    "systemctl_failed.txt",
    "journalctl_err.txt",
    "systemd_analyze.txt",
    "smartctl_health.txt",
]

AREAS = [
    "Displays and scaling",
    "Audio",
    "Wi-Fi and Ethernet",
    "Bluetooth",
    "Power",
    "System services",
    "Keyboard and mouse",
    "Appearance",
    "Accessibility",
    "Accounts",
    "Privacy and firewall",
    "Notifications",
    "Storage",
    "Startup apps",
    "Hardware summary",
]


class LinuxIntegration(unittest.TestCase):
    def run_flag(self, flag):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        return subprocess.run([BIN, flag], capture_output=True, text=True, timeout=120)

    def test_health_self_test_passes(self):
        run = self.run_flag("--test-health")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"health self-test: \d+ passed, 0 failed")
        for needle in (
            "proc/stat totals are read",
            "meminfo gives total and available",
            "loadavg gives three averages",
            "df rows are parsed",
            "the DRM driver name is read from the symlink",
            "a hwmon temperature is converted to Celsius",
            "battery capacity and status are read",
            "failed units are listed",
            "recent errors are listed",
            "boot stages are parsed",
            "SMART health is read as one line",
            "a closed surface takes no sample",
            "an empty sample has no invented GPU",
        ):
            self.assertIn(needle, run.stdout)

    def test_integration_self_test_passes(self):
        run = self.run_flag("--test-integration")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"linux integration self-test: \d+ passed, 0 failed")
        for needle in (
            "all areas are available when the tools answer",
            "nothing is available on an empty host",
            "an action is refused when the tool is missing",
            "a refused action runs no command",
            "a Wi-Fi change runs nmcli with fixed arguments",
            "a Bluetooth change runs bluetoothctl with fixed arguments",
            "a power profile change runs powerprofilesctl",
            "no action runs through a shell",
            "no action carries a password or secret",
            "every area has a label and a service",
        ):
            self.assertIn(needle, run.stdout)

    def test_fixtures_exist(self):
        for name in FIXTURES:
            path = os.path.join(ROOT, "tests", "fixtures", "linux", name)
            self.assertTrue(os.path.exists(path), path)

    def test_integration_document_is_complete(self):
        path = os.path.join(ROOT, "docs", "LINUX_INTEGRATION.md")
        self.assertTrue(os.path.exists(path))
        text = open(path, encoding="utf-8").read()
        for heading in (
            "## 1. Feature",
            "## 2. Engine audit",
            "## 3. Control Centre and Settings coverage",
            "## 4. System Health readers",
            "## 5. Focus",
            "## 6. Verification",
        ):
            self.assertIn(heading, text)
        for area in AREAS:
            self.assertIn(area, text, f"area missing from the map: {area}")
        for engine in (
            "shell/src/display_audio.rs",
            "shell/src/network.rs",
            "shell/src/power.rs",
            "shell/src/hardware.rs",
            "shell/src/health.rs",
            "shell/src/focus.rs",
            "shell/src/prefs.rs",
            "shell/src/updates.rs",
            "shell/src/security.rs",
        ):
            self.assertIn(engine, text)
        flat = re.sub(r"\s+", " ", text)
        self.assertIn("No physical hardware has been tested", flat)
        self.assertIn("TARGET-UNVERIFIED", text)

    def test_no_shell_strings_in_the_integration_module(self):
        path = os.path.join(ROOT, "shell", "src", "integration.rs")
        text = open(path, encoding="utf-8").read()
        for forbidden in ('"sh"', '"bash"', '"cmd"', "Command::new"):
            self.assertNotIn(forbidden, text, f"shell string in integration.rs: {forbidden}")
        self.assertIn("pkexec", text)
        self.assertIn("fn run_action", text)

    def test_control_and_settings_show_unavailable_reasons(self):
        control = open(os.path.join(ROOT, "shell", "src", "screens", "control.rs"), encoding="utf-8").read()
        settings = open(os.path.join(ROOT, "shell", "src", "screens", "settings.rs"), encoding="utf-8").read()
        # Control Center keeps only quick essentials and says plainly when
        # one of them is missing on this machine.
        self.assertIn("integration.available(", control)
        self.assertIn("No Bluetooth adapter found", control)
        self.assertIn("brightness can't be changed", control)
        # Settings gates each system control on the probed tool and says why
        # when it is missing; every change goes through IntegrationAction.
        self.assertIn("integration.available(", settings)
        self.assertIn("Not available here: {}", settings)
        self.assertIn("integration.reason(", settings)
        self.assertIn("Cmd::IntegrationAction(", settings)

    def test_probe_script_exists_and_parses(self):
        path = os.path.join(ROOT, "scripts", "qa-linux-integration.sh")
        self.assertTrue(os.path.exists(path))
        text = open(path, encoding="utf-8").read()
        self.assertIn("--test-health", text)
        self.assertIn("--test-integration", text)
        self.assertIn("--health-probe", text)
        self.assertIn("/proc/loadavg", text)
        self.assertNotRegex(text, r"\brm\s+-rf\b")


if __name__ == "__main__":
    unittest.main()
