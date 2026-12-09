# Aether Connect

Aether Connect joins AetherOS to the phones, tablets and computers a person
already owns. It is deliberately small: discovery stays on the local link,
pairing needs the same code on both screens, every capability is switched
separately, and a received file is checked before it is called delivered. It
never runs what it receives.

The shell talks to one local service, `aether-connect`, over a line protocol.
No part of the interface reaches a device directly. When the service is not
installed, the window says so and changes nothing.

## 1. Discovery

Aether lists devices it can reach through four paths, each an adapter behind
the same device record:

- **Wi-Fi** on the same network, through mDNS/DNS-SD (`_aether-connect._tcp`).
- **Bluetooth** for pairing when both devices are in range.
- **Local network** discovery for machines that do not answer mDNS, using the
  service's own subnet scan.
- **QR pairing** for a device whose address is easier to scan than to find.

Each device shows its name, kind (phone, tablet, laptop, desktop, TV, watch),
operating system, address, connection state, signal quality, transports,
battery (when reported) and capability list. A device is not trusted because
it is visible: pairing is a separate, explicit act, and mutual authentication
means both sides show the same six-digit code before a key is stored.

```text
device id=phone name=Pixel%208 kind=phone os=android addr=192.168.1.23 \
  quality=86 trans=wifi,bt key=AA:11:22 paired=1 connected=1 battery=64 \
  caps=clipboard,notifications,battery,files,links,media,controls,messages \
  enabled=clipboard,notifications,battery,files,links
```

The engine drops any advertisement whose address is not on the local link
(private or link-local IPv4, `fe80::`/`fd::`/`::1`, `.local`, `bluetooth:`,
`qr:`, `.lan`). Rejections are counted and shown in Security, so a public
address that tries to look like a nearby phone is visible rather than silent.

## 2. File sharing

Files move one command at a time, streamed so progress is real rather than
simulated:

```text
aether-connect send --id phone --file /path/review.pdf
progress 1048576 2097152
sha256 9f2c… 9f2c…
done
```

- **Send, receive, multiple files.** Several paths queue; only one stream runs,
  the rest wait in `Queued` and start in order.
- **Selective folders.** A folder is shared by adding its files to the outbox;
  nothing is exposed implicitly and a folder grant can be revoked.
- **Progress and cancel.** Each stream reports bytes; Cancel ends the process
  and the transfer is marked `Cancelled`, never `Done`.
- **Pause and resume.** Pause stops the stream at the current byte; Resume
  continues with `--resume` when the receiver supports it, otherwise the file
  restarts and the interface says which happened.
- **Integrity.** The receiver reports its digest; it is compared with the local
  one. Only an equal digest is `Verified`. A missing digest is `Not verified`,
  a different digest fails the transfer. The completion notification repeats
  the distinction.
- **Never execute.** Received files are written and listed. Nothing is opened,
  made executable or run, and no shell is involved in any command.

Files that look like keys, password stores, wallets or environment files
(`.key`, `.pem`, `.p12`, `.pfx`, `.kdbx`, `.ovpn`, `.gpg`, `.seed`, `.env`,
`id_rsa`, names containing `password` or `wallet`) need a second confirmation
before they leave the machine.

## 3. Cross-device features

Each capability has its own switch, stored per device, and can be turned off
without touching the others:

| Capability | What it does | Notes |
| --- | --- | --- |
| Clipboard | Text clipboard between devices | Credential-like text is dropped |
| Notifications | Mirror notifications | Per-app filtering on the phone |
| Battery | Report charge and charging state | Read-only |
| Files | Send and receive | Verified with SHA-256 |
| Shared links | Open a link on the other device | The URL only |
| Media | Transfer photos, audio, video | Original file, no re-encode |
| Media controls | Play, pause, next, previous, volume | Transport commands only |
| Messages | Optional device-to-device messages | Off until enabled per device |

A capability the platform does not allow is shown as `restricted` with the
reason, and cannot be switched on. On iOS, background clipboard and
notification access is not available to third-party apps; the interface marks
those capabilities restricted and says the adapter can only offer them while
the app is open. **Aether Connect does not claim full iOS integration.**

## 4. Privacy and security

- **Encrypted connections.** Sessions use Noise IK with a per-device key; the
  stored fingerprint is what the person sees when they pair.
- **Authenticated pairing.** Six-digit code on both screens, explicit consent
  on this side, limited attempts, and the code is cleared after success or
  cancellation.
- **No unrestricted discovery.** Off-link advertisements are rejected before a
  device is shown, and the platform's own firewall rules limit the service to
  the local subnet.
- **No credential sync.** Passwords, cookies, tokens and private keys are not a
  capability. Clipboard and message text that looks like a credential
  (`BEGIN PRIVATE KEY`, `password=`, `Authorization: Bearer`, `Cookie:`) is
  refused rather than synchronized.
- **Explicit consent.** Content access (clipboard read, notification mirror,
  file send) happens only after the person enables that capability for that
  device, and sensitive files ask again per transfer.
- **Immediate revocation.** The Devices and Security sections list every paired
  device with a Revoke action. Revoking removes the key and all capabilities at
  once; the device falls back to `Unpaired`/`Unreachable` and pairing again
  needs a new code.

## 5. Architecture

```text
shell (Rust/egui)
  screens/connect.rs      Aether Flow dashboard
  connect.rs              model, line protocol, throttled scan, streamed transfers
  connect/engine.rs       pairing, capabilities, AI plans, local-link and credential guards
  connect/support.rs      scripted runner, self-test, capture demo
        │  aether-connect <verb> …
        ▼
aether-connect service (native Linux)
  discovery: avahi/mDNS, BlueZ, subnet probe
  transport: Noise IK over TCP, QUIC where available
  adapters:  android/ (KDE Connect-compatible), ios/ (restricted, app-open only),
             linux/ (native), other/ (documented interface)
```

The shell prefers existing Linux services over new daemons: avahi for mDNS,
BlueZ for Bluetooth, the distribution's firewall for subnet isolation, and
KDE Connect's Android adapter where it is already installed. Platform support
lives in separate adapters, so an Android change cannot break the Linux path,
and an iOS adapter can expose only what the platform permits.

## 6. Interface

The **Aether Flow** device dashboard has four sections:

- **Overview** — paired, connected, active and nearby counts; the paired device
  list with quality and capability counts; the Aether AI card and, when a plan
  exists, the proposed transfer with its files.
- **Devices** — every nearby and paired device, with Pair, Connect, Disconnect
  and Revoke; the live pairing card with the six-digit code and a confirmation
  field; QR code entry.
- **Transfers** — the outbox, one send action per file, and each transfer with
  progress, state, digest result, Pause, Resume and Cancel.
- **Security** — the transport and privacy guarantees, dropped off-link
  advertisements, and a per-device capability matrix where every switch is one
  click, plus Revoke.

Connection quality is shown as a word (Excellent, Good, Fair, Poor) derived
from the service's own measurement, never invented. A restricted capability is
greyed with its reason.

## 7. Aether AI

Aether AI can locate a paired device and propose a transfer through authorized
APIs only:

- `plan_for("send the review to my phone")` matches a paired, connected device
  with file transfer enabled and a file in the outbox; it produces a plan, not
  a transfer.
- The plan is shown with the device, each file and a sensitive marker. Nothing
  moves until **Approve** is pressed, and the dialog repeats the destination.
- A sensitive file always needs that approval, even when the request came from
  Aether AI.
- An unknown device, a disabled capability or an empty outbox produces a
  refusal with a reason instead of a guess.

Aether AI never sees device content, never holds a key, and cannot revoke or
pair on its own.

## 8. Testing

`--test-connect` drives the real engine against a scripted `aether-connect`
service, so pairing, transfers and revocation can be tested on a host with no
phone and no network. The harness covers 130 checks:

- an empty host: no service, no invented devices, refusals that name the
  service;
- discovery: four on-link devices listed, a public address dropped and counted,
  identity, quality, transports, fingerprint, battery, capability defaults;
- pairing: wrong code, missing consent, matching code, safe starting
  capabilities, revocation clearing every capability;
- connections and independent capability switches, including the iOS
  restriction;
- transfers: streamed progress, verified digest, missing digest reported as
  unverified, digest mismatch failing the file, sensitive-file confirmation,
  cancel, pause, resume after a drop, queueing several files;
- QR pairing with a local address accepted and a public one refused;
- Aether AI plans: refusal before approval, send after approval, unknown
  device refusal;
- credential guards and the local-link rule;
- no shell, no execution of received files, and only the connect service is
  spoken to.

```sh
cd shell
cargo build --release
./target/release/aether-shell.exe --test-connect   # 130 passed, 0 failed
python tests/test_connect.py                       # same checks from the suite
```

`tests/test_connect.py` also checks the required source files and the sections
of this document. Layout proofs for the dashboard live in
`design/renders/connect-*.svg`, and its four sections are captured at 1280x800
in `design/renders/live/connect-*.png`.

### What could not be tested here

This host runs Windows and has no second device, no Linux Bluetooth stack and
no avahi. Everything above is verified against the scripted service and the
real UI rendering; **no physical phone, tablet or second computer was paired**,
so real-world latency, range, Bluetooth pairing and iOS behaviour remain
unmeasured. The interface reports that honestly rather than implying a live
device.

No command is run through a shell, no received file is executed, and the engine
does not claim a digest it did not receive.
