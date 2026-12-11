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
