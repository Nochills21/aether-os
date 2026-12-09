# Aether AI performance

## Measured with a real model (Windows, 5 December 2026)

Every number below comes from one run of `python ai/scripts/real-roundtrip.py` on
this host. **These are Windows figures, not Linux figures.** Platform: Windows 11
10.0.26300, Python 3.12.10, AMD Ryzen AI 7 445 (6 cores / 12 threads, Zen 5),
23.7 GiB RAM, CPU-only inference (`-ngl 0`, 6 threads, context 2048), Qwen2.5-1.5B
Q4_K_M.

| Metric | Value | Method |
|---|---|---|
| Model load, process start to `/health` | **2.1 s** | `ServerProcess.start` wall clock |
| Time to first token | **161 ms** | first SSE content event |
| Generation rate | **42.2 tokens/s** | llama.cpp `timings.predicted_per_second` |
| Model working set | **1,764 MB** | `GetProcessMemoryInfo` on the llama-server PID |
| Control-plane RSS, model loaded | **25.4 MB** | same call, on the Python process, mid-run |
| Control-plane RSS, model unloaded | **23.5 MB** | `scripts/measure-control-plane.py` |
| Chat round trip (retrieve, decide, answer) | 3.06 s | agent timing |
| Document question with citation | 0.77 s | agent timing |
| Tool call through the Broker (`sys.info`) | 0.45 s | agent timing |
| Test suite | 136 tests, 20.0 s | `unittest discover` |

The **≤ 50 MB control-plane target holds in both states**, at 23.5 MB idle and
25.4 MB with the model answering, because the model runs in its own process. The
cost of that design is the model's own 1.76 GB, which is why the loader unloads
after 300 s idle.

Working set is not RSS, and Windows is not Linux; treat the control-plane figure
as the right order of magnitude for either.

## AI cost, reported separately

| State | Resident cost |
|---|---|
| No model loaded (idle) | 0 MB model, 23.5 MB control plane |
| 1.5B Q4_K_M loaded, measured | **1,764 MB** working set, 25.4 MB control plane |
| 3B Q4_K_M loaded | ~2.3 GB (manifest `ram_mb`, not run) |
| After 300 s idle | unloaded, back to idle cost |

`ModelManager.maybe_unload` is tested with a fake clock; only the 1.5B figure above
is measured.

## Why there is no idle CPU figure

This build has no resident daemon: each `aether` command is a short-lived
process. Idle CPU is therefore zero by construction, and reporting "0%" would be
a trick rather than a measurement. The only unattended work would be the
one-minute reminder timer, which reads one SQLite table and exits; that timer is
packaged in `ai/packaging/` but not installed or enabled here, so this build has
no unattended work at all.

That is also a limitation: a socket-activated daemon is unfinished, so the
control plane does not stay warm between requests. On a 4 GB machine, that trade
is deliberate.

## Resource controls

- The packaged `aether-ai-reminders.service` (not installed) sets `MemoryMax=64M`, `Nice=10`,
  `IOSchedulingClass=idle`, `NoNewPrivileges`, `ProtectSystem=strict`,
  `ProtectHome=read-only`, and a single writable path.
- The index is capped at 500 files per call by default and 400 chunks per file;
  chunking bounds the worst case on a huge log file.
- Search loads chunks into memory per query. For a personal corpus that is fine;
  it is O(n) in index size, and a corpus of 10^6 chunks would need a different
  retrieval structure. Not a problem V1 claims to solve.
- No polling loop, no background inference, no continuous capture.

## Unmeasured, and therefore not claimed

- Linux RSS and PSS for the control plane. All figures above are Windows working
  set.
- Memory mapped vs resident split inside the model process; the working set
  includes pages the kernel can reclaim.
- Indexing throughput on a real home directory.
- Battery impact, and idle CPU on a real session (there is no resident daemon to
  measure).
- 3B and 7B profiles: the 2.3 GB figure is the manifest's declared cost, not a
  measurement.

`bench/bench-ai.sh` in the OS tree still defines the Linux throughput measurement
to run once a Linux host exists; the numbers above do not replace it.
