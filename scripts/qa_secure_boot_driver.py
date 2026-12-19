#!/usr/bin/env python3
"""QEMU/KVM Secure Boot check for an AetherOS ISO (Linux/WSL, root, KVM).

Boots the ISO through its real UEFI chain under OVMF Secure Boot:
OVMF_CODE_4M.secboot.fd with OVMF_VARS_4M.ms.fd (Microsoft and Debian keys).
A painted live desktop proves the firmware accepted the signed chain.

This is a virtual-machine check only; physical hardware is NOT TESTED.
"""

import argparse
import hashlib
import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qa_install_driver as qa  # noqa: E402

OVMF_SECBOOT_CODE = "/usr/share/OVMF/OVMF_CODE_4M.secboot.fd"
OVMF_MS_VARS = "/usr/share/OVMF/OVMF_VARS_4M.ms.fd"


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def stage_secure_boot_desktop(work, iso, results):
    vars_path = os.path.join(work, "secboot-vars.fd")
    shutil.copy2(OVMF_MS_VARS, vars_path)

    with open(os.path.join(work, "firmware.txt"), "w", encoding="utf-8") as handle:
        handle.write("OVMF Secure Boot code: %s\n" % OVMF_SECBOOT_CODE)
        handle.write("  sha256 %s\n" % sha256(OVMF_SECBOOT_CODE))
        handle.write("OVMF Microsoft/Debian vars: %s\n" % OVMF_MS_VARS)
        handle.write("  sha256 %s\n" % sha256(OVMF_MS_VARS))
        handle.write("ISO: %s\n" % iso)
        handle.write("  sha256 %s\n" % sha256(iso))
        handle.write("NOTE: QEMU/KVM virtual firmware only; physical hardware NOT TESTED.\n")

    vars_bytes = open(OVMF_MS_VARS, "rb").read()
    has_ms = b"Microsoft Corporation UEFI CA" in vars_bytes or b"Microsoft UEFI CA 2023" in vars_bytes
    has_debian = b"Debian UEFI Secure Boot" in vars_bytes
    results.add(
        "secure-boot: OVMF vars carry Microsoft UEFI CA and Debian Secure Boot keys",
        has_ms and has_debian,
        "Microsoft=%s Debian=%s" % (has_ms, has_debian),
    )

    args = [
        "-drive", "if=pflash,format=raw,readonly=on,file=%s" % OVMF_SECBOOT_CODE,
        "-drive", "if=pflash,format=raw,file=%s" % vars_path,
        "-device", "virtio-scsi-pci,id=scsi0",
        "-drive", "file=%s,if=none,id=cd0,format=raw,readonly=on,media=cdrom" % iso,
        "-device", "scsi-cd,drive=cd0,bus=scsi0.0",
        "-boot", "order=d",
    ]
    vm = qa.VM(work, "secboot-live", args)
    try:
        ppm = os.path.join(work, "secure-boot-desktop.ppm")
        png = os.path.join(work, "secure-boot-desktop.png")
        pressed = False
        menu_deadline = time.time() + 90
        while time.time() < menu_deadline:
            time.sleep(2)
            try:
                vm.screendump(ppm)
                width, height, colors, _ = qa.ppm_stats(ppm)
            except (qa.VMError, OSError):
                continue
            if width == 800 and height == 600 and colors >= 30:
                vm.type_keys("\n")
                pressed = True
                break
        if not pressed:
            vm.type_keys("\n")
        deadline = time.time() + 300
        ok = False
        detail = ""
        while time.time() < deadline:
            time.sleep(8)
            try:
                vm.screendump(ppm)
                qa.ppm_to_png(ppm, png)
            except (qa.VMError, OSError):
                continue
            width, height, colors, dark = qa.ppm_stats(ppm)
            detail = "%sx%s colours=%d dark=%.2f" % (width, height, colors, dark)
            if qa.looks_like_desktop(ppm):
                ok = True
                break
        results.add(
            "secure-boot: ISO live desktop paints under OVMF Secure Boot (screendump)",
            ok,
            "%s (%s)" % (png, detail) if detail else png,
        )
    except qa.VMError as exc:
        results.add(
            "secure-boot: ISO live desktop paints under OVMF Secure Boot (screendump)",
            False,
            str(exc)[-700:],
        )
    finally:
        vm.stop()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("iso")
    parser.add_argument("work")
    args = parser.parse_args()
    iso = os.path.abspath(args.iso)
    work = os.path.abspath(args.work)
    os.makedirs(work, exist_ok=True)
    results = qa.Results(work)
    try:
        stage_secure_boot_desktop(work, iso, results)
    except Exception as exc:  # record and fail, do not leave a false PASS
        results.add("secure-boot: stage aborted", False, str(exc)[-700:])
    print("qa-secure-boot: %s" % ("FAILED" if results.failed else "OK"), flush=True)
    return 1 if results.failed else 0


if __name__ == "__main__":
    sys.exit(main())
