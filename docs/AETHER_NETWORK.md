# Aether Network Center

Aether Network Center is the one place AetherOS reads and changes its network:
Wi-Fi, Ethernet, profiles, VPN, DNS, proxy and the tests that explain a slow or
broken link. It is a front end over the networking service the distribution
already runs — NetworkManager via `nmcli`. WireGuard and OpenVPN profiles are
activated through NetworkManager, and the presence of the `wg` and `openvpn`
tools is reported, not assumed. Aether does not implement its own supplicant,
DHCP client or resolver, and it never invents state a service did not report.

The window has six sections: **Overview**, **Wi-Fi**, **Ethernet**, **VPN**,
**DNS & proxy**, **Diagnostics**. The left rail shows the link state, and a
footer names the service behind the controls.

```
cargo run -- --screen network        # the Network Center window
cargo run -- --test-network          # scripted self-test, exits 0/1
cargo test --test test_network       # parsers, policy and diagnostics
```

## 1. What backs each control

| Area | Read from | Changed through |
| --- | --- | --- |
| Link state, interfaces, addresses | `nmcli device status`, `nmcli device show` | — |
| Wi-Fi scan and join | `nmcli device wifi list` | `nmcli device wifi connect … passwd-file …` |
| Profiles, saved networks, auto-connect | `nmcli connection show` | `nmcli connection modify <profile> connection.autoconnect` |
| VPN | connection type `wireguard` / `vpn`, `wg` / `openvpn` presence | `nmcli connection up/down` |
| DNS | `IP4.DNS` and `IP4.DOMAIN` on the device | `nmcli connection modify <profile> ipv4.dns …` |
| Proxy | `proxy.method` and `proxy.pac-url` on the active profile | `nmcli connection modify <profile> proxy.method / proxy.pac-url` |
| Link reachability | `nmcli networking connectivity check` (feeds the link badge) | — |
| Diagnostics | `ping`, `getent hosts` | read-only probes |

Writes target the active **connection profile by name**, which is what
`nmcli connection modify` and `connection up` accept — not the device name. If
no profile is active, the change is refused rather than aimed at a guess.

A missing service is a visible state, not an error dialog: without `nmcli` the
window says **No networking service**, lists nothing, invents nothing, and every
change is refused when approved, before any command runs.

## 2. Dashboard

The Overview shows:

- **Connection status** and the interface carrying it, with the SSID and signal
  when the link is Wi-Fi.
- **IP configuration**: address, gateway, DNS servers, IPv6 and MTU.
- **Activity**: the interface counters (received / sent), the current rate
  derived from those counters, and a session graph. The graph is fed by the
  counters, not by synthetic traffic.
- **Internet measurement** only when one has been run: latency and download.
- **VPN status**, including whether the tunnel has completed a handshake.

**Link speed and internet speed are deliberately different fields.** The link
speed is what the adapter and cable negotiated (`/sys/class/net/<dev>/speed`, or
the active BSS rate the radio reports). It is labelled *link*, and the interface
says in words that it is not what the internet delivers. Internet speed appears
only as a measurement with a timestamp. When no measurement exists the field
reads **not measured**; Aether never substitutes the link rate for it.

## 3. Wi-Fi

- **Discovery** lists in-range networks sorted by the active one, then signal.
  Each row shows security, band, channel, signal percentage and quality, BSSID,
  and whether the network is saved.
- **Secure connection.** A password is typed into a masked field. The key goes
  to `nmcli` through a private passwd-file (mode 0600 on Unix, unique name,
  removed immediately) rather than the process argument list, so it does not
  appear in `ps`, a log, a notification or the approval card. The field is
  cleared on submit, on cancel and on failure. A rejected key produces wording,
  never an echo of the key.
- **Saved networks** are NetworkManager connection profiles, listed with their
  auto-connect state and a Forget action. The same list is where Wi-Fi and VPN
  profiles appear; the key material stays in NetworkManager's own store and
  Aether keeps no copy.
- **Auto-connect** is a per-profile switch, applied through NetworkManager.
- **MAC randomization** reads the active profile's
  `802-11-wireless.cloned-mac-address`: `random` or `stable` shows **on**, and
  anything else (**permanent**, unset) shows **off**. The switch is therefore a
  read-back state, not an Aether assumption, and it is applied as
  `cloned-mac-address random|permanent`. The `ABOUT RANDOM MAC` note explains
  that it helps against passive tracking and that networks pinning an address
  may refuse it.
- **Diagnostics** live in their own section and are started, not polled.

An open network is labelled **Open** and the approval card says traffic can be
read by anyone nearby. Aether never reports "secure" for an empty security
field.

## 4. Ethernet and Bluetooth

**Ethernet** lists every wired interface with its state, address, gateway, MAC,
driver, MTU and received/sent counters. The link rate comes from
`/sys/class/net/<dev>/speed`; a disconnected port reads **link down · no rate
negotiated** instead of showing a stale or assumed rate. A note states that the
negotiated rate is not what the internet delivers. The section performs no
destructive action — **Rescan** simply re-reads the machine, and wired profiles
appear with the other saved profiles under Wi-Fi → Saved networks.

**Bluetooth networking** is an honest, narrow control: the switch asks for
approval and then runs `rfkill unblock bluetooth` or `rfkill block bluetooth`.
It does not create a PAN or share a connection itself; pairing and any Bluetooth
networking remain the Bluetooth stack's job. The card says so.

## 5. VPN and privacy

WireGuard and OpenVPN profiles appear when NetworkManager knows about them;
their availability is reported separately (`WireGuard available` / `not
installed`). Each row shows the kind, endpoint, DNS, received/sent counters and
the handshake. A tunnel whose interface is up but has no handshake is marked
**up without a handshake** and is a failed diagnostic check — an interface name
is not evidence that traffic is tunnelled.

Aether states plainly that a VPN keeps traffic off the local network and hides
the client address from the far side; it does **not** claim anonymity. The VPN
section, the approval card and the status advice all repeat that limit.

## 6. DNS, proxy and approval

DNS shows the current servers, the search domains read from `IP4.DOMAIN`, and
the resolver name. **encrypted** is only printed when `resolvectl status`
reports DNS-over-TLS (`+DNSOverTLS` or `DNSOverTLS=yes`); the presence of a
local stub resolver is not treated as proof. Other transports (DoH, or a
resolver provided by a VPN) are not detected. A custom list can be entered and
applied to the active profile; **Automatic** clears the manual servers and
brings the profile up again so the profile's own DNS settings apply.

Proxy offers **Off** and **Automatic (PAC)**, because those are the only proxy
settings a NetworkManager profile carries: `proxy.method` (`none` / `auto`) and
`proxy.pac-url`. NetworkManager has no per-protocol manual proxy fields, so
Aether does not offer a manual `host:port` it could not apply; per-protocol
manual proxies belong to the desktop's own proxy settings. The panel reads the
mode and PAC URL back from the active profile instead of assuming Off.

**Bluetooth** sits in this section too; its switch is the rfkill control
described in section 4.

Every change is a **Pending** request rendered as an approval card with Apply
and Cancel. Nothing runs until Apply. This covers joining, disconnecting,
forgetting, auto-connect, VPN up/down, DNS, proxy, MAC randomization and
Bluetooth networking. The same rule applies when Aether AI proposes a change.

## 7. Diagnostics

**Run tests** probes, in order:

1. **Link** — is any interface up with a configuration?
2. **Gateway** — `ping -c 4 -W 2 <gateway>`.
3. **DNS** — `getent hosts example.com`.
4. **Internet** — `ping -c 4 -W 2 1.1.1.1`.
5. **Packet loss** and **latency** from that probe.
6. **Signal** — the radio's own percentage (below 35% fails, below 55% warns).
7. **VPN** — handshake state.

Each row shows the status, the measured value and either what it means or the
fix. The rules are pure functions over the probe results, so the same code is
what the tests assert and what the window shows:

- gateway fails → the problem is local or the router;
- gateway passes but internet fails → the uplink, not the local link;
- DNS fails while addresses still work → name lookup, not connectivity;
- loss ≥ 20% fails, any loss warns; latency ≥ 150 ms fails, ≥ 80 ms warns;
- no link → dependent checks are **not tested**, never guessed.

**Measure speed** is separate and explicit: one latency probe and a bounded
(8 s, ~5 MB) download via `curl`. It fills the *internet measurement*, not the
link speed. Upload is left unmeasured rather than estimated.

## 8. Aether AI

The Overview has an ask field. The answer is built from the values Aether has:
link, signal, measured latency/loss/DNS, VPN handshake. It names what it does
not have ("the internet side has not been measured") instead of guessing, and
it offers Diagnostics when a test is the right next step.

If the request would change the configuration (for example "set my DNS to
8.8.8.8"), the answer becomes a *Review change* action that opens the same
approval card. Prose never grants authority: the capability is the command the
Engine already has, gated on an explicit Apply.

## 9. Performance and offline behaviour

- The link is read at most once every 20 s, only while the Network Center window
  is open. That periodic read also refreshes the cached Wi-Fi list; Aether never
  requests an explicit rescan on a timer, and probes run only from a button.
- Diagnostics and speed tests run on a worker thread and report through a
  channel; the UI never blocks on `nmcli` or `ping`.
- A gap between frames longer than 45 s is treated as a resume from sleep and
  triggers one fresh read.
- Offline is a first-class state: status **Disconnected**, no invented Wi-Fi
  rows, every dependent diagnostic marked *not tested*, and the advice sentence
  says what can still be done (join a saved network).
- No command runs through a shell. Every command is a fixed program and
  argument list; SSIDs and profile names are single arguments, never
  interpolated into a string.
- The Wi-Fi key exists in memory only for the length of the approval. `Secret`
  implements neither `Debug` nor `Display`, is cleared when dropped, and is
  written only to the passwd-file described above. Rust does not promise that
  cleared memory is zeroed, and this document says so rather than overclaiming.

## 10. Tests

`shell/tests/test_network.rs` (12 tests) covers:

| Test | Guarantee |
| --- | --- |
| `terse_output_keeps_escaped_colons` | An SSID or BSSID containing `:` parses into the right fields. |
| `security_and_band_are_classified` | WPA2/3, 802.1X, WEP and open networks are distinguished; channels map to bands. |
| `saved_profiles_mark_the_active_one` | Saved profiles carry auto-connect and active state. |
| `ping_parsing_reports_loss_and_latency` | Average latency and loss come from `ping`; 100% loss is a failure. |
| `the_engine_reads_a_live_connection` | The full read path (device, Wi-Fi, saved, VPN, DNS) works against scripted `nmcli`, and the link rate is not presented as internet speed. |
| `dns_and_proxy_changes_wait_for_approval` | No command runs before approval; a pending change can be cancelled. |
| `a_wifi_key_never_becomes_an_argument` | The key is absent from argv, text and notices, and travels by passwd-file. |
| `a_missing_network_manager_is_reported_without_inventing_state` | Offline/no-service behaves honestly; changes still ask first and do not run. |
| `diagnostics_name_the_layer_that_failed` | DNS, internet and gateway failures are classified separately; no link skips dependent checks. |
| `a_vpn_without_a_handshake_is_not_called_healthy` | Handshake state decides health; the advice never promises anonymity. |
| `an_ai_request_to_change_config_still_requires_approval` | AI answers from evidence and any change becomes an approval card. |
| `changes_target_the_profile_not_the_device` | DNS changes modify and re-activate the connection profile by name. |

`--test-network` additionally drives the same engine through 49 checks: parsing,
the approval gate, secret redaction, offline behaviour, diagnostic
classification, VPN health and the AI flow. `--capture-all` renders every
section at 1280x800 and 1920x1080, plus approval, key-entry, offline and failure
states, from demo data with no system reads.

## 11. Limits

- Aether depends on NetworkManager; a distribution using another stack is
  reported as **No networking service** rather than half-working.
- Bluetooth control is `rfkill` unblock/block only. There is no PAN
  implementation, and Aether does not pair devices or share a connection.
- DNS-over-TLS is read from `resolvectl status`. DoH, DNSCrypt and
  VPN-provided encrypted resolvers are not detected, and Aether does not
  configure encryption at all — a resolver change needs its own approval flow.
- Proxy support is the NetworkManager profile model: method and PAC URL. Manual
  per-protocol proxy hosts are not part of that schema and are not offered. If
  the profile's proxy values cannot be read, the panel shows Off until a change
  is applied and read back.
- Internet upload is not measured. The download sample can be limited by the
  far side; the window says so.
- MAC randomization depends on the driver supporting `cloned-mac-address`; the
  switch shows the profile value, a rejected change surfaces nmcli's error, and
  if the profile value cannot be read the switch keeps its last known state
  (off at start-up).
- Saved VPN secrets remain in NetworkManager's keyring; Aether neither reads nor
  displays them.


## Batch B4 note

- The integration map probes `nmcli`, `resolvectl`, `rfkill`, `wg` and
  `openvpn` with `--version`. Settings -> System enables the Wi-Fi on/off
  buttons only when `nmcli` answered; they run `nmcli radio wifi on|off` with
  fixed arguments. Bluetooth power uses `bluetoothctl power on|off`.
- The Control Centre System services block shows Wi-Fi, Bluetooth and power
  availability and names the missing tools.
- No Wi-Fi password or secret is an argument or a log line. The WSL Linux probe
  is recorded in `MISSION_LOG.md` Batch B4; no radio exists in QEMU or on this
  host, so Wi-Fi and Bluetooth hardware stay NOT TESTED.
