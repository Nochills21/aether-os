# Aether Organization

Aether Organization is the management layer of AetherOS: three installation
modes, a central administration console, enrollment, signed policy, identity,
application deployment, compliance and audit, for schools, universities,
businesses and enterprises. Personal mode remains the unmanaged default.

This document describes what this build actually does, what it does not do, and
how the boundary between the two is kept visible in the interface.

---

## 1. Summary and status

| Area | State in this build |
| --- | --- |
| Organization modes | Personal, School and Enterprise, switchable in the console; stored with the organization. |
| Administration console | A native window with six places: Overview, Devices, People, Policies, Applications, Audit. |
| Enrollment | Single-use, time-limited codes, mode-checked, redeemed into a group; the redemption API is implemented and tested. |
| Roles and permissions | Eight roles with explicit permission lists; least privilege is a property of the tables, not a convention. |
| Policies | Signed envelopes with revision, targets, expiry and revocation; merging by revision; refused when unsigned, unverified or revoked. |
| Offline behaviour | Cache freshness, security-rule retention, deferred changes, and a hard block on expired or revoked caches. |
| Device actions | Lock, revoke access, locate, remove organization data, erase workspace, erase device, assistance; each authorized, approval-gated and audited. |
| BYOD separation | A personal device may lose organization data, never its personal data; erase-device is refused for BYOD. |
| School mode | Classrooms, allowlists, age-band browsing, restricted settings, exam mode with a visible window, shared and temporary accounts. |
| Enterprise mode | Departments, catalogs, update rings, VPN/network/certificate policy keys, managed workspaces, lost-device procedures. |
| Aether AI | Organization denials are expressed as Capability Broker capabilities; no second permission system. |
| Management server transport | **Not implemented.** No HTTP client, no sync, no invented "connected" state. |
| Policy signature cryptography | Ed25519 verification of the canonical policy envelope against a pinned public key, implemented in the management client boundary. No server transport or signing host. |
| Real device telemetry | **Not read.** Encryption and Secure Boot are `Option`; unknown is shown as unknown and treated as at-risk. |

Sample data in captures and screenshots is labelled as sample data; it is never
written over a real console state (`save` is skipped for the demo fixture).

---

## 2. Organization modes

| Mode | Managed | Purpose |
| --- | --- | --- |
| Personal | No | The unmanaged default. No organization, enrollment or administrator; every administrative permission is unavailable. |
| School | Yes | Classrooms, student and teacher profiles, allowlists, age-appropriate browsing, exam mode, shared computers. |
| Enterprise | Yes | Departments, compliance, managed workspaces, VPN/network/certificate policy, lost-device procedures, BYOD. |

Mode is an organization property. Devices record the mode they were enrolled in,
and a policy only reaches a device when the modes match, so switching an
organization's mode never silently reinterprets existing device records.

### Branding without breaking Aether Flow

Organizations may set a name, accent, wallpaper and logo. The accent must be a
six-digit hex colour and must stay visible against the Aether Flow surface
(contrast at least 1.5:1) with at least one readable label colour (3:1). Invalid
or invisible branding is refused with a reason and the previous values stay;
the theme tokens themselves are not rewritten.

---

## 3. Architecture

The endpoint side is intentionally small: the console is a local record store
plus pure policy evaluation. It has no polling loop, no background service and
no network client, so it cannot become a resident corporate dashboard on a
personal machine.

```
management server  ──signed policy, enrollment, commands──▶  device agent
        ▲                                                        │
        │  audit, compliance, check-in                           │
        └────────────────────────────────────────────────────────┘
```

Three server deployments were evaluated:

| Deployment | Control | Operational load | Data location | Good fit |
| --- | --- | --- | --- | --- |
| On-premises | Highest; the organization owns hardware and keys | Highest: power, patching, backups, staff | Inside the organization's building | Strict residency with in-house IT |
| Self-hosted | High; own cloud tenant, same server role | Medium: patching and backups, no hardware | Organization's cloud account and region | Residency without a server team; larger fleets |
| Hosted | Lowest; Aether operates the server | Lowest | Aether's infrastructure, governed by contract | Small fleets without residency constraints |

`recommend_deployment` implements this as a stated trade-off: residency plus
in-house staff recommends on-premises, residency without staff recommends
self-hosting, a small fleet without residency recommends hosted, and a large
fleet without residency recommends self-hosting. It returns its reasoning, not
a score.

**Transport status:** `server_issues` requires HTTPS and certificate pinning,
and reports that no management transport exists in this build. The console reads
the local cache and never displays a successful sync. A real deployment needs a
server implementation; nothing here pretends one is connected.

---

## 4. The administration console

One window, `Aether Organization`, opens from the launcher or with
`--screen organization`.

| Place | What it shows |
| --- | --- |
| Overview | Organization counts, compliance, deployment recommendation, server and cache state, the transparency card, branding. |
| Devices | Inventory with filters (all, classroom 7B, 8A, BYOD), compliance per device, applied and refused policies, and the action set. |
| People | Accounts, roles, account kind, permission list, groups, identity provider state, account revocation. |
| Policies | Every revision with trust state, rules, targets, expiry, revocation, the offline cache and exam controls. |
| Applications | Catalog with approval state, deployment, update rings. |
| Audit | Compliance report and the append-only administrative log, newest first, capped at 500 entries locally. |

Every consequential action (device action, account revocation, policy
revocation, enrollment code, exam start, application deployment) opens an
approval card that names the actor, the target and the effect. Cancelling writes
no audit entry; approving writes one. A refusal is shown as a reason, never as a
silent no-op.

---

## 5. Identity and accounts

| Role | May |
| --- | --- |
| Owner | Everything, including organization settings. |
| Administrator | Devices, enrollment, accounts, policies, applications, updates, compliance, audit, remote actions, exam authorization, identity providers. Not organization-level settings. |
| IT support | Devices, compliance, audit, remote assistance, lock. Not policies, not account management, not erase. |
| Teacher | Exam authorization, application deployment, compliance. |
| Manager | Compliance, audit, application deployment. |
| Employee | No administrative permission. |
| Student | None. |
| Shared computer | None. |

Least privilege is enforced by `Role::permissions()`; there is no wildcard and
no inheritance. An account that is suspended, revoked or an expired temporary
account cannot act, even if its role would allow the action.

Shared computers and temporary accounts carry an expiry. The console shows the
kind (`Standard`, `Temporary`, `Shared`) and when temporary access ends.

Identity providers are configured for OIDC, SAML 2.0 or LDAP/Active Directory
with an issuer, client/application ID, claimed domains and a group claim.
Validation is structural only: HTTPS issuer, non-empty client ID, at least one
real domain, a group claim. A provider is shown as **"Configured, not verified:
no sign-in has been tested"** until a sign-in is actually recorded; this build
never sets that flag, because it cannot perform one. SSO, LDAP and SAML
enforcement therefore remain a server and client integration, not a claim of
this window.

---

## 6. Enrollment

1. An account with `Enroll devices` asks for a code for a group.
2. Approval issues a code valid for 24 hours and one use, bound to the current
   organization mode and group.
3. `redeem` checks the code, its expiry, its remaining uses and the mode, then
   creates a device record in that group with no policy revision yet.
4. A code cannot be reused, cannot enrol a second device, cannot cross modes and
   is rejected once expired.

The console issues codes; the device-side enrollment client redeems them. Both
paths are implemented and covered by tests; neither contacts a server.

---

## 7. Policies, signatures and revisions

A policy revision is an envelope:

| Field | Meaning |
| --- | --- |
| `id`, `name` | Stable identity shown to administrators. |
| `revision` | Higher revisions win when rules collide. |
| `rules` | Key/value configuration, including security and AI keys. |
| `targets` | Group ids; empty means the whole organization. |
| `mode` | The mode the revision belongs to. |
| `expires_at` | Zero means no expiry; otherwise the revision is refused after it. |
| `revoked` | A revoked revision is never applied. |
| `key_id`, `signature` | The signing key that made the envelope. |
| `signature_verified_by` | Set by the management client after it verified the signature. |

A revision is applied only when it has a signature, a recorded verification,
is not revoked and has not expired. `effective_policy` merges the applied
revisions in revision order, so the highest revision wins any shared key, and
records every refusal with its reason. The console shows both lists.

**Verification boundary.** The Policies place can verify the selected revision
against the organization's pinned Ed25519 public key, read from `management.pub`
beside the console state (`console.json`). The signed bytes are the canonical
envelope: a `aether-policy-v1` format tag, `id`, `name`, `mode`, `revision`,
rules, sorted targets, `expires_at`, `revoked` and `key_id`. The signature and
the recorded verification label are excluded, so a changed rule or target no
longer verifies.

A valid signature records `signature_verified_by = "Aether management client
(Ed25519)"` and an audit entry. A wrong key, altered envelope, malformed
signature, revoked revision or expired revision is refused and nothing is
recorded. The pinned key file is provisioned out of band; verification proves
the envelope matches that key, not that the key itself came from a trusted
server. No transport, envelope download or signing host exists in this build.

---

## 8. Offline and network resilience

| Cache state | Meaning | Behaviour |
| --- | --- | --- |
| Fresh | `now < expires_at` | Every cached rule applies. |
| Stale | Expired less than 72 hours ago | Security rules stay enforced; changes are deferred until the server is reachable. |
| Expired | Older than that | Managed access is blocked; security rules are still never dropped. |
| Revoked | A revocation covered the applied revision | Managed access is blocked until the device re-enrols. |

Security rules that survive a stale cache: `require-disk-encryption`,
`require-secure-boot`, `https-only`, `block-unsigned-apps` and
`session-lock-minutes`. The console never silently disables a security
requirement because the server is unreachable; it reduces convenience, not
protection, and it says which of the two happened.

---

## 9. Device management

| Action | Permission | Notes |
| --- | --- | --- |
| Lock | Lock device | Locks the managed session; organization data stays. |
| Revoke access | Revoke access | Signs out of organization services, resets the policy revision, requires re-enrollment. |
| Locate | Locate device | Requires a recorded lawful basis; refused with an empty basis. |
| Remove organization data | Remove organization data | Personal (BYOD) devices only; the managed workspace and account go, personal files stay. |
| Erase managed workspace | Remove organization data | BYOD with a separate workspace. |
| Erase device | Erase device | Organization-owned devices only; refused for BYOD because it would destroy personal data. |
| Remote assistance | Remote assistance | A session the person on the device can see and end; no assistance transport is implemented in this build, and the console says so. |
| Enroll | Enroll devices | Issues a code; the device redeems it. |

Every action passes `authorize`, which checks the actor's state and expiry, the
role permission, the device's organization and mode, the BYOD separation rules
and the lawful-basis requirement, before an approval card appears. Approving
executes and appends an audit entry naming actor, action, target, outcome and
detail. Lost-device procedure is Lock → Locate (with basis) → Revoke access →
Erase device for organization-owned hardware, with each step auditable.

---

## 10. School mode

- Student and teacher profiles come from roles; classrooms are groups.
- Application allowlists are a signed policy rule (`student-app-allowlist`);
  the catalog refuses entries that are not approved or not valid for the mode.
- Age-appropriate browsing is policy (`browsing.age-band`,
  `browsing.tracking-protection`), evaluated on the device.
- Restricted settings are policy keys; students hold no administrative
  permission at all.
- Classroom device groups target policies; there are no per-student overrides.
- Shared computers use `Shared` accounts with no permissions and temporary
  accounts carry an expiry.
- Teacher-authorized software: a teacher may deploy an approved catalog entry;
  a student may not deploy anything.
- **Exam mode** exists only in School mode, is authorized by a teacher or
  administrator, runs for a stated number of minutes, shows a visible banner to
  students, restricts applications and network through policy, ends
  automatically, and records both start and end in the audit log. It is not a
  covert control.
- **No surveillance.** This project implements no webcam, microphone, screen or
  keystroke monitoring, and no code path to enable one.

---

## 11. Enterprise mode

Enterprise controls are signed policy keys, enforced on the device by the
agent, and displayed here as rules — the console does not pretend to configure a
network stack it cannot reach.

| Capability | Policy key example | Where it is enforced |
| --- | --- | --- |
| VPN | `vpn.required`, profile name | Device network client |
| Network policy | `network.wifi-profile`, `network.block-ssid` | Device network manager |
| Security certificates | `cert.install` (for example the organization root CA) | Device trust store |
| Managed workspace | `byod.workspace = separate`, `byod.remove-on-exit` | Device workspace manager |
| Device compliance | Encryption, Secure Boot, check-in, applied revision | Console evaluation and report |
| Remote support | Assistance action, visible and endable by the user | Device session layer |
| Software catalog | Approved entries, mode scope, signed internal builds | Console catalog and package manager |
| Update policy | `update-ring` → ring with delay, channel, automatic flag | Device update service |
| Lost device | Lock, locate with basis, revoke, erase | Console actions and audit |

BYOD devices get a separate managed workspace: organization applications and
data live there, and removing the organization from the device removes that
workspace, never the personal side.

---

## 12. Aether AI under organization policy

Organization restrictions are denials of the existing Capability Broker
capabilities (`aether_shell::skills::Capability`), not a parallel permission
system:

| Capability | Rule key | Personal | School default | Enterprise default |
| --- | --- | --- | --- | --- |
| `NetworkAccess` | `ai.allow-network` | allowed | denied | denied |
| `ReadFiles`, `WriteFiles`, `DeleteFiles` | `ai.allow-files` | allowed | denied | denied |
| `RunCommands`, `ControlApplications` | `ai.allow-automation` | allowed | denied | denied |
| `Clipboard` | `ai.allow-clipboard` | allowed | denied | allowed |
| `ReadSystemInfo` | `ai.allow-system-info` | allowed | allowed | allowed |

A policy revision may grant or deny any of these. Denial is explicit and names
the key, so the AI surface can explain why a capability is unavailable. The
organization cannot grant itself access to personal AI memory, personal
conversations or personal files: those are not capabilities a policy contains,
and the transparency card lists them as outside the organization's reach.

---

## 13. Privacy boundaries

Shown to the user in the console's transparency card, and enforced by the data
model:

| The organization can see | The organization cannot see |
| --- | --- |
| Device compliance, applied policies, installed catalog applications | Personal files, passwords, private browsing |
| Security events and administrative actions | Personal Aether AI memory or conversations |
| Enrollment and check-in metadata | Content of the person's documents |

Unknown facts are never rounded up to compliant: unreported encryption or
Secure Boot puts a device at risk and is listed as "not reported".

---

## 14. Interface and performance

- A dedicated window, not a takeover of the desktop. Closing it stops everything;
  there is no resident poller.
- The console reads local records and computes compliance on demand; it has no
  timers, no background thread and no network I/O.
- Aether Flow is retained: same surfaces, radii, type scale and focus rings; the
  organization changes accent, name and wallpaper, not the design language.
- Approval cards, refusal reasons and audit entries keep consequential actions
  deliberate rather than one-click.

---

## 15. Testing

```
cargo test --test test_organization
cargo run -- --test-organization
```

The 25 integration tests and the executable self-test cover:

- enrollment: single use, expiry, mode mismatch, unknown codes;
- identity: role permission tables, suspended and expired accounts, least
  privilege;
- policies: unsigned, unverified, revoked and expired revisions refused,
  revision-order merging, group targeting;
- signatures: an Ed25519-signed envelope verifies with the pinned key, a rule
  change after signing is refused, and a different key is refused;
- offline: fresh, stale, expired and revoked caches, security-rule retention;
- devices: BYOD erase refused, organization data removal, workspace erase,
  organization-owned erase, lawful-basis requirement for location, and device
  recovery only through a fresh enrollment after revocation;
- school: exam authorization, student refusal, mode restriction;
- applications: pending-review and mode-mismatch refusal, deployment audit;
- AI: capability defaults per mode, policy grants and denials naming the key;
- branding: invalid hex, invisible accent, valid application;
- identity provider: insecure issuer, missing domains, malformed domain;
- compliance: unreported facts at risk, clean device compliant;
- persistence: save and load round-trip in a temporary directory;
- audit: approval required, cancellation writes nothing, the log is bounded.

Captures: 16 files under `design/renders/live/organization-*.png` (six places
at 1280×800 and 1920×1080, plus approval, BYOD, exam and personal-mode states).

---

## 16. Limits

- No management server transport, HTTP client or server implementation.
- Policy signatures are verified locally with a pinned Ed25519 key; there is no
  key distribution, server authentication or signing host. An envelope still
  arrives with the console state rather than from a server.
- No real device telemetry: encryption and Secure Boot are unknown unless
  reported, and unknown is at-risk.
- Identity provider configuration is not a tested sign-in; SSO, LDAP and SAML
  enforcement are integrations this build does not claim.
- Remote assistance has no transport; the action explains that and is audited.
- Application deployment records and audits the intent; installation is the
  device package manager's job and is not reported back here.
- No webcam, microphone, screen or keystroke surveillance exists anywhere in the
  project.
