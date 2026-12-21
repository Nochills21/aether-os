# Shell memory record

One section per queue row and phase: `scripts/measure-memory.sh <row> <before|after|current>`.
Every run starts the release binary with `--memory-demo` in a temporary state
folder, reads the three printed phases, and samples the process tree while it
runs. Working set is the shell process only; the tree lists the shell and every
process seen under it during the run. A host that cannot sample the tree says
so instead of inventing one.

Record `before` before a change lands and `after` on the same row; that pair is
what the mission reports. A row measured once, with no pair, is marked
`current` so it is never mistaken for a comparison.

### 19 — current

- host: Windows (MINGW64_NT-10.0-26300 x86_64), 12 logical processors
- binary: `shell/target/release/aether-shell.exe`
- measured: 2026-12-11T09:40:27Z (temporary state folder, no saved session)

| Phase | Working set | Private | Peak | Children |
| --- | --- | --- | --- | --- |
| Cold start | 174.4 MiB | 248.2 MiB | 192.4 MiB | 1, 7.4 MiB |
| Multitasking: Files, Terminal and Hub open | 190.6 MiB | 243.5 MiB | 192.4 MiB | 0, 0.0 MiB |
| Idle after closing them | 191.5 MiB | 243.5 MiB | 192.4 MiB | 0, 0.0 MiB |

Processes seen during the run (1):

| PID | Parent | Name | Working set |
| --- | --- | --- | --- |
| 29744 | 15484 | aether-shell.exe | 192.8 MiB |

### 21 — before

- host: Windows (MINGW64_NT-10.0-26300 x86_64), 12 logical processors
- binary: `shell/target/release/aether-shell.exe`
- measured: 2026-12-21T18:24:48Z (temporary state folder, no saved session)

| Phase | Working set | Private | Peak | Children |
| --- | --- | --- | --- | --- |
| Cold start | 187.2 MiB | 185.6 MiB | 187.2 MiB | 1, 2.5 MiB |
| Multitasking: Files, Terminal and Hub open | 195.1 MiB | 175.1 MiB | 195.1 MiB | 0, 0.0 MiB |
| Idle after closing them | 195.9 MiB | 175.4 MiB | 195.9 MiB | 0, 0.0 MiB |

Processes seen during the run (3):

| PID | Parent | Name | Working set |
| --- | --- | --- | --- |
| 15044 | 21872 | df.exe | 0 MiB |
| 21872 | 3848 | aether-shell.exe | 197.3 MiB |
| 6272 | 21872 | cat.exe | 0 MiB |

### 21 — after

- host: Windows (MINGW64_NT-10.0-26300 x86_64), 12 logical processors
- binary: `shell/target/release/aether-shell.exe`
- measured: 2026-12-21T18:04:34Z (temporary state folder, no saved session)

| Phase | Working set | Private | Peak | Children |
| --- | --- | --- | --- | --- |
| Cold start | 187.1 MiB | 182.8 MiB | 187.1 MiB | 2, 9.3 MiB |
| Multitasking: Files, Terminal and Hub open | 196.8 MiB | 177.3 MiB | 196.8 MiB | 0, 0.0 MiB |
| Idle after closing them | 197.9 MiB | 177.7 MiB | 197.9 MiB | 0, 0.0 MiB |

Processes seen during the run (2):

| PID | Parent | Name | Working set |
| --- | --- | --- | --- |
| 23436 | 3624 | aether-shell.exe | 137.7 MiB |
| 23764 | 23436 | cat.exe | 0 MiB |
