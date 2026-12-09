#!/usr/bin/env python3
"""Measure the control plane's resident memory.

Target: <= 50 MB idle for the control plane (everything except the model).
Builds a Runtime against an empty state directory, touches nothing, and reports
its own RSS once imports have settled.

If the measurement itself fails, this exits 2 with "INVALID" - never PASS. A
memory gate that passes at 0.0 MB because the query failed is worse than no
gate at all.
"""

from __future__ import annotations

import os
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

GATE_MB = 50.0


def rss_mb() -> tuple[float | None, str]:
    """Return (megabytes, source) or (None, reason) when measurement fails."""
    if os.path.exists("/proc/self/status"):
        try:
            with open("/proc/self/status", encoding="ascii", errors="replace") as fh:
                for line in fh:
                    if line.startswith("VmRSS:"):
                        return float(line.split()[1]) / 1024.0, "/proc/self/status VmRSS"
        except OSError as exc:
            return None, f"cannot read /proc/self/status: {exc}"
        return None, "VmRSS not present in /proc/self/status"

    if os.name != "nt":
        return None, "no supported RSS source on this platform"

    import ctypes
    from ctypes import wintypes

    class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
        ]

    try:
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        psapi.GetProcessMemoryInfo.argtypes = [
            wintypes.HANDLE,
            ctypes.POINTER(PROCESS_MEMORY_COUNTERS),
            wintypes.DWORD,
        ]
        psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
        kernel32.GetCurrentProcess.restype = wintypes.HANDLE

        counters = PROCESS_MEMORY_COUNTERS()
        counters.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS)
        handle = kernel32.GetCurrentProcess()
        if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
            return None, f"GetProcessMemoryInfo failed (error {ctypes.get_last_error()})"
        return counters.WorkingSetSize / (1024.0 * 1024.0), "GetProcessMemoryInfo WorkingSetSize"
    except (OSError, AttributeError) as exc:
        return None, f"Windows memory API unavailable: {exc}"


def main() -> int:
    from aether_ai.runtime import Runtime

    before, before_source = rss_mb()

    with tempfile.TemporaryDirectory() as tmp:
        rt = Runtime.build(state_dir=Path(tmp))
        try:
            time.sleep(0.5)  # let SQLite and imports settle
            used, source = rss_mb()
            grants = len(rt.broker.grants())
            chunks = rt.store.query("SELECT COUNT(*) AS n FROM chunks")[0]["n"]
            model = rt.models.status()
        finally:
            rt.close()

    print(f"platform:            {sys.platform}")
    print(f"measurement:         {source}")
    print(f"before Runtime:      {before:.1f} MB" if before is not None else f"before Runtime:      n/a ({before_source})")
    if used is None:
        print(f"control-plane RSS:   INVALID ({source})")
        print("result:              INVALID - measurement failed, not a pass")
        return 2
    print(f"control-plane RSS:   {used:.1f} MB")
    print(f"grants / chunks:     {grants} / {chunks}")
    print(f"model loaded:        {model['loaded']} ({model['ram_mb']} MB when loaded)")
    if used <= GATE_MB:
        print(f"result:              PASS (<= {GATE_MB:.0f} MB target)")
        return 0
    print(f"result:              FAIL (>{GATE_MB:.0f} MB target)")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
