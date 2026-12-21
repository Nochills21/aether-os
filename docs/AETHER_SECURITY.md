# Aether Security Center

> Aether Security Center is the central security and privacy management application for AetherOS. It gives users meaningful control without requiring advanced technical knowledge, and it reports verified state only.

## 1. Purpose

Aether Security Center brings security and privacy into one place that reads like a control panel, not a marketing dashboard.

- It shows the security and privacy state the system can verify.
- It lets users inspect and change meaningful permissions.
- It explains unfamiliar access in plain language.
- It alerts when something needs attention, without flooding the user with noise.
- It does not invent a numerical security score and it does not claim protection that has not been verified.

## 2. Security dashboard

The dashboard displays:

- System security status.
- Firewall status.
- Application permissions.
- Sandbox status.
- Disk encryption status.
- Secure Boot status where supported.
- Available security updates.
- Recent security events.
- Failed authentication attempts where available.

If a piece of state cannot be verified on the current system, the dashboard says so plainly. It does not fill gaps with guesses or numbers.

## 3. Application security

Users can inspect and manage:

- Filesystem permissions.
- Network access.
- Camera and microphone.
- USB devices.
- Screen capture.
- Clipboard access.
- Sandboxing.
- Application installation sources.

Each permission is shown with what it means, not just a toggle. The goal is to make access understandable, not to overwhelm the user with raw technical options.

## 4. Firewall

Aether Security Center integrates nftables and suitable per-application network controls where supported.

It provides:

- Inbound connection rules.
- Outbound application rules.
- Network activity information.
- Temporary permission grants.
- Rule inspection and revocation.

The interface explains unfamiliar network access clearly and avoids burying the user in details. When a rule or grant needs review, the user can see why it exists and revoke it.

## 5. Privacy

Privacy controls include:

- Microphone and camera controls.
- Application activity.
- Location-service permissions where applicable.
- AI data access and exclusions.
- Local data management.
- Telemetry configuration.
- Privacy audit history.

Local data is managed locally. Private documents, conversation history and personal memory are not uploaded to external AI services for core functions.

## 6. Security notifications

Aether Security Center provides understandable alerts for:

- Suspicious behavior.
- Outdated software.
- Unexpected permissions.
- Failed security operations.

The notification system is tuned to avoid false alarms and unnecessary notifications. Alerts explain what happened and what the user can do about it.

## 7. Aether AI

Aether AI may explain security events and recommend improvements.

It must not:

- Disable protection.
- Grant itself permissions.
- Make security-critical changes without authorization.

Security-critical decisions remain under user control.

## 8. Design and testing

Aether Security Center follows Aether Flow.

It uses real system data and actual security controls where the host provides them. Where a host integration is not available, the center reports that limitation honestly.

Testing covers:

- Sandbox violations.
- Firewall rules.
- Permission revocation.
- Unauthorized access attempts.

## 9. Honest limitations

Aether Security Center is a transparency layer. It reports what it can verify and marks the rest as unknown or unsupported. It does not:

- Invent a numerical security score.
- Claim a locked-down state it has not measured.
- Pretend a host feature is available when it is not.

## 10. Lock screen authentication

The Aether lock screen verifies the account password before it shows the desktop.
It never stores a password and never compares a hash itself.

- **Linux:** it calls the system PAM stack through the `aether-shell` service.
  The installed profile includes `common-auth`, so the distribution's account
  policy, password hashing and lockout rules apply.
- **Windows:** it calls `LogonUserW` with the interactive logon type for the
  current `USERDOMAIN\USERNAME` account. A domain or Microsoft-account logon
  that the API cannot validate is reported as a failure.
- An empty password is refused before the operating system is called.
- Five failed attempts start a 30-second cooldown. A successful authentication
  clears the counter.
- `Escape` clears the field; it never unlocks. Only a successful check removes
  the lock screen.

The Linux PAM path ran in the B2 QEMU session: a wrong password showed the error
and `/run/aether-session.log` recorded `auth: pam_authenticate failed`, and the
wizard password then unlocked the desktop. Physical PAM remains NOT TESTED. The
Windows path was exercised with a deliberately wrong password; it refused the
input.

## 11. Companion implementation note

The implementation contract and test harness live alongside the code in the AetherOS shell. This document is the user-facing description of what the center does and how it behaves.

## 12. Security review (Batch B9)

The B9 security review is recorded in `SECURITY-REVIEW.md` at the repository
root. It covers the installer, rescue environment, package installation and
privilege prompts, firewall/AppArmor defaults, Aether Connect and the
supply chain. Result: no open critical or high finding. Fixed in B9: Connect
beacon source filtering, bounded and expiring pairing entries, wrong-code
throttling, `O_NOFOLLOW` on `.part` files, the over-broad `aether-*` hostname
rule, and token-shaped test fixtures. Now fixed in the 21 December candidate:
`snow` 0.10.2 (RUSTSEC-2026-0626; the build host now uses rustc 1.89.0). Open
but explained: `curve25519-dalek` 4.1.3
(low; affected backend only compiled by nightly rustc), `quick-xml` 0.30.0
(high CVSS but build-time only, not reachable at runtime) and six unmaintained
crate notices. `gitleaks` is clean after documented allowlists. The Security
Center still reports what it can verify, does not invent a score, and does not
claim AppArmor or firewall-enforcement checks that were not run in a guest.
