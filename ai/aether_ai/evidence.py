"""System facts gathered without a shell, a daemon or elevated privileges.

Everything here is read-only and comes from the kernel's own interfaces
(/proc, /sys) or the C library. There is no `subprocess` call, so there is no
command string for an injected document to influence.
"""

from __future__ import annotations

import os
import platform
import shutil
from dataclasses import dataclass
from typing import Callable


@dataclass
class Metric:
    name: str
    value: float | str
    unit: str
    source: str

    def render(self) -> str:
        if isinstance(self.value, float):
            return f"{self.name}: {self.value:.2f} {self.unit}".rstrip()
        return f"{self.name}: {self.value} {self.unit}".rstrip()


def _linux_meminfo() -> tuple[float, float]:
    total = available = 0.0
    with open("/proc/meminfo", encoding="ascii", errors="replace") as fh:
        for line in fh:
            if line.startswith("MemTotal:"):
                total = float(line.split()[1]) / 1024.0
            elif line.startswith("MemAvailable:"):
                available = float(line.split()[1]) / 1024.0
    return total, total - available


def _windows_meminfo() -> tuple[float, float]:
    # GlobalMemoryStatusEx via ctypes: no subprocess, no WMI dependency.
    import ctypes

    class MEMORYSTATUSEX(ctypes.Structure):
        _fields_ = [
            ("dwLength", ctypes.c_ulong),
            ("dwMemoryLoad", ctypes.c_ulong),
            ("ullTotalPhys", ctypes.c_ulonglong),
            ("ullAvailPhys", ctypes.c_ulonglong),
            ("ullTotalPageFile", ctypes.c_ulonglong),
            ("ullAvailPageFile", ctypes.c_ulonglong),
            ("ullTotalVirtual", ctypes.c_ulonglong),
            ("ullAvailVirtual", ctypes.c_ulonglong),
            ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
        ]

    stat = MEMORYSTATUSEX()
    stat.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(stat)):
        raise OSError("GlobalMemoryStatusEx failed")
    total = stat.ullTotalPhys / (1024.0 * 1024.0)
    used = (stat.ullTotalPhys - stat.ullAvailPhys) / (1024.0 * 1024.0)
    return total, used


def memory() -> Metric:
    if os.path.exists("/proc/meminfo"):
        total, used = _linux_meminfo()
        source = "/proc/meminfo"
    else:
        total, used = _windows_meminfo()
        source = "GlobalMemoryStatusEx"
    return Metric("used memory", round(used), "MiB", f"{source} (total {total:.0f} MiB)")


def disk(path: str = "/") -> Metric:
    target = os.path.abspath(path)
    usage = shutil.disk_usage(target)
    free_gib = usage.free / (1024 ** 3)
    total_gib = usage.total / (1024 ** 3)
    return Metric("free disk", round(free_gib, 1), "GiB", f"{target} (total {total_gib:.1f} GiB)")


def cpu() -> Metric:
    count = os.cpu_count() or 0
    load: float | str = "n/a"
    if hasattr(os, "getloadavg"):
        try:
            load = round(os.getloadavg()[0], 2)
        except OSError:
            load = "n/a"
    return Metric("cpu load (1m)", load, "", f"{count} logical cpus; os.getloadavg")


def uptime() -> Metric:
    seconds: float | None = None
    if os.path.exists("/proc/uptime"):
        with open("/proc/uptime", encoding="ascii", errors="replace") as fh:
            seconds = float(fh.read().split()[0])
    else:
        import ctypes

        seconds = float(ctypes.windll.kernel32.GetTickCount64() / 1000.0)
    return Metric("uptime", round(seconds / 3600.0, 1), "h", "/proc/uptime or GetTickCount64")


def os_info() -> Metric:
    return Metric("os", f"{platform.system()} {platform.release()}", "", "platform")


COLLECTORS: dict[str, Callable[[], Metric]] = {
    "mem": memory,
    "disk": disk,
    "cpu": cpu,
    "uptime": uptime,
    "os": os_info,
}


def collect(metric: str) -> Metric:
    if metric not in COLLECTORS:
        raise KeyError(metric)
    return COLLECTORS[metric]()
