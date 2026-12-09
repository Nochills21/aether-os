# Aether Organization Builder

The image builder lets a school, university or company turn one description of
a computer into a branded, signed AetherOS installation image and deploy it to
selected device groups through the administration console.

It is a native part of AetherOS: `WindowId::Builder` opens the same Aether Flow
surface as every other application, under a separate window rather than over the
desktop. Open it with **Aether Image Builder** in the launcher or
`--screen builder`.

**What this build is.** The builder owns the specification, the reproducible
artifact identity, the verification record, the release gate, the update
channels and the deployment job record. It is not an ISO build host: it cannot
boot an ISO, partition a disk, install a package or hold a signing key. Those
results are recorded from a build or signing host and labelled as recorded, and
an image without them is never presented as deployable. The exact boundary is
listed under [What is not implemented](#what-is-not-implemented).

## Editions

| Edition | For | Template supplies |
| --- | --- | --- |
| School Edition | Schools and universities | Student/teacher sign-in, classroom layout, exam mode, restricted installation, age-appropriate browsing |
| Enterprise Edition | Companies and institutions | Employee/administrator profiles, department applications, VPN and certificates, compliance policy, managed workspaces |
| Custom Edition | Organizations with their own plan | The Aether Flow foundation only; every application, policy and control is chosen explicitly |

A profile is a starting point, not a hidden switch. The **Profile** place shows
exactly what the template puts into the image, and applying it is audited and
replaces application, policy, security and enrollment defaults.

## The image specification

One `ImageSpec` carries every decision the image makes:

| Group | Fields |
| --- | --- |
| Identity | Organization name, accent, wallpaper, logo |
| Login | Welcome title and the managed notice shown on the login screen |
| Experience | Theme, dock position and size, desktop layout, shortcut icons, language, keyboard layout |
| Software | Default applications, store catalog, packages, optional bundles |
| Defaults | Default setting map and keyboard shortcut map |
| Policies | Policy revision identifiers the device applies after enrollment |
| Security | Disk encryption, Secure Boot, firewall, signed apps only, session lock, USB storage, remote assistance, telemetry |
| Network | Management endpoint, proxy, DNS, Wi-Fi profile, VPN requirement, organization certificate |
| Enrollment | Short-lived code or identity-provider sign-in, token lifetime, device identity requirement |
| Recovery | Recovery partition, rescue shell, documented recovery steps |
| Hardware | Named profiles with minimum memory and disk, UEFI and network boot |
| Updates | Update channel the image starts on |

Branding is validated with the same rules as the administration console: the
accent must be a six-digit hex colour that stays visible against the Aether Flow
surface, and a label colour must read on it. Branding changes the accent,
wallpaper, logo and welcome copy; it does not rewrite Aether Flow tokens.

The **Branding** and **Experience** places render a login-screen preview and a
desktop preview straight from the specification, including dock edge, included
applications and the managed notice, before any image is generated.

## Importing the organization catalog

Software, policies and device groups are not retyped into the builder. The
Software place has **Import organization**, which reads the current Organization
Mode console state and copies:

- the application catalog, with its approval state and edition eligibility;
- every policy, including unverified ones, so the builder can show what exists;
- only policies that are signed, signature-verified, unrevoked and unexpired are
  applied to the image (`policy_ids`);
- the organization branding, after the same contrast and readability checks the
  console uses;
- groups, with their device counts taken from the console's inventory.

The import is one-way: the builder never writes to the organization, and a
personal console imports its own catalog the same way. It requires the
`EditImage` permission, refuses an empty application catalog or unusable
branding, removes included applications that the organization no longer
approves, and records an audit entry. The engine test is
`builder_imports_the_organization_catalog`.

After an import the builder stores a link to the console's saved state and a
canonical catalog digest, not an independent catalog. It re-reads the file at
most every two seconds while the window is open, and every generation begins by
re-reading it, so a build cannot use a catalog the organization has already
replaced. If the file is missing, invalid, empty or unreadable, the last catalog
stays visible for inspection, the Software place says the console is
unavailable, and generation is refused rather than producing an image from stale
data. `builder_reads_the_console_catalog_and_refreshes_before_building` covers a
console edit being picked up and the unreadable-console refusal.

What this does not do: it does not sign a policy, install an application, or
prove the console and the image agree at deployment time. The saved file is on
the build host, not on the device; a deployment service must re-check the catalog
against the signed policy set when it installs.

## Reproducible artifact identity

`ImageSpec::canonical()` writes every decision as sorted `key=value` lines and
`digest()` hashes them with FNV-1a 64 into sixteen hexadecimal characters.

- Two identical specifications always produce the same digest.
- A changed accent, application, order, shortcut or policy changes the digest.
- A build stores the digest it was generated from, so the console can say
  whether the current specification still reproduces it.

The digest proves identity, not authorship. It is explicitly **not** a
cryptographic signature; that is the signing host's signature over the same
digest, recorded separately.

## Verification and the release gate

Ten checks are evaluated for every build:

| Check | Evaluated by | What it covers |
| --- | --- | --- |
| Bootability | Build host | Booting the artifact |
| Installation | Build host | An unattended installation on real hardware or a VM |
| Package availability | Engine | Every included application exists, is approved and belongs to the edition; store entries exist |
| Branding consistency | Engine | Accent contrast, wallpaper/logo paths, login title and managed notice |
| Security policies | Engine | Encryption, Secure Boot, firewall, signed apps, session lock, policy signature trust, no embedded secrets |
| Device enrollment | Engine | Workflow chosen, token lifetime within 24 hours, token never stored, device identity required, HTTPS endpoint |
| Network configuration | Engine | Proxy URL, DNS addresses, VPN certificate, Wi-Fi profile |
| Update functionality | Engine | The named channel exists for this organization |
| Recovery | Engine | Recovery partition, rescue shell, documented steps |
| Hardware compatibility | Engine | At least one profile, sane memory and disk minima |

Bootability and installation start as **Not run**. A build is deployable only
when every check has passed and its signature has been verified:

```
release_gate(build) = no failed check
                    + no unrun check
                    + a signature with a recorded verification
                    + a content digest
```

The **Build** place shows every check with its state, the exact blockers, and
whether the current specification still reproduces the build. Nothing in the UI
offers to publish or deploy a blocked build, and the engine refuses it if asked
directly.

### Recording build-host results

The console cannot run the tests. When a build host is configured, an
authorized account can **Record boot + install**, which stores the build host's
result with `source = BuildHost` and a detail that says it was recorded, not run
here. The audit entry names the host. Without a configured host nothing can be
recorded.

Signatures work the same way: the signing host signs the digest with the
organization image key, and the console records the verified signature. The
console holds no key and offers no "sign" action.

## No secrets in images

Installation images never contain administrator passwords, private keys,
recovery secrets or reusable enrollment credentials. `embedded_secrets()` scans
every string in the specification for credential markers (`password=`,
`secret=`, `api_key`, bearer tokens, private-key headers, `token=`) and the
build fails its security check if any is found. The report names the **field**,
never the value, so refusing a secret cannot leak it.

Enrollment is by a short-lived, single-use token issued to one device at first
boot, or by signing in through the organization identity provider. The image
carries only the endpoint, the workflow and the token lifetime.

## Builds

A build records: identifier, version, edition, creation time, content digest,
artifact name and estimated size, signature, the ten checks, target groups,
channel and publication time. Generation is a two-step, audited action: request,
then approve. The version is derived from the highest existing build
(`1.4.0 → 1.4.1`), ignoring pre-release suffixes such as `-beta`.

An estimated size is labelled as an estimate: it is the sum of catalog package
sizes plus a fixed base, not a measured ISO.

## Update channels

| Channel | Purpose |
| --- | --- |
| Stable | What the whole fleet runs |
| Testing | A smaller ring that takes a version first |
| Organization | A channel the organization runs itself, for a site or a pilot |

Each channel tracks a current version, a rollout percentage, an approved
version, a rollback target, a history and a frozen flag.

- **Approval** is recorded against a build version before publishing.
- **Publishing** requires a deployable build and an approval for that exact
  version. A staged channel starts at 10%.
- **Rollout** advances 10% → 50% → 100% in confirmed, audited steps, and stops
  at 100%.
- **Rollback** returns to the recorded earlier version at 10% and clears the
  approval, so the rolled-back version must be approved again before it can be
  republished.
- **Freeze** stops publication on the channel.

## Deployment

A deployment job records the build, version, method (USB, network or PXE),
target group, device count, unattended and staged flags, stage, progress,
errors, recovery note and last update.

- Only a deployable build can be queued, and only by a role with the deploy
  permission.
- PXE is offered only when at least one hardware profile has both UEFI and
  network boot; the console shows the count.
- Queuing requires approval. The job starts at **Queued / 0%**: the console
  never advances a job by itself. Progress arrives through
  `record_progress(..)` from the deployment service, and each recorded change is
  audited as recorded by the deployment service.
- A failed job can be retried; retry keeps device data and resumes from the last
  recorded stage. Nothing in recovery silently erases a disk.

**No deployment transport is implemented in this build.** USB preparation,
network installation, PXE, post-install configuration and configuration
synchronization are modelled as a job record with recorded progress, which is
stated in the Deploy place and in the audit details. The bundled sample jobs are
sample data.

## Permissions

Image building is a separate authority from day-to-day administration:

| Permission | Owner | Administrator | IT support | Everyone else |
| --- | --- | --- | --- | --- |
| Edit the image | yes | yes | no | no |
| Generate a build | yes | yes | no | no |
| Record verification | yes | yes | yes | no |
| Record a signature | yes | no | no | no |
| Deploy | yes | yes | no | no |
| Manage channels | yes | yes | no | no |

The signing key belongs to a separate signing host, recorded by the owner; an
administrator can run the fleet but cannot manufacture a trusted image.

## Privacy and organizational boundaries

The image builder carries organization configuration, not people's data. It has
no field for employee or student files, messages, browsing history, passwords or
Aether AI memory. The specification names policies by identifier; the policy
content is signed and delivered by the administration console after enrollment.

The login screen always carries the managed notice, so a branded image still
tells the person that the computer belongs to an organization. School images
apply the school's browsing and installation restrictions through the existing
policy engine, and exam restrictions stay visible and teacher-authorized; no
covert webcam, microphone, screen or keystroke capture exists in this or any
other AetherOS module.

## Testing

| Command | What it proves |
| --- | --- |
| `cargo test --test test_builder` | 24 integration tests: digest reproducibility, secret refusal, specification validation, the gate, build-host recording, signature trust, approval, channels, rollout, rollback, deployment, retry, profiles, permissions, audit bounds, persistence |
| `aether-shell --test-builder` | The executable self-test, which exercises the engine directly and touches only a temporary directory |
| `AETHER_CAPTURE_FILTER=... aether-shell --capture-all design/renders/live` | The builder's eight places at 1280×800 and 1920×1080 plus blocked, ready, custom, publish, deploy-failed and rollback states |

The demo fixture is Northside Academy's sample image program: a published 1.3.0
stable image, a 1.4.0 build waiting for build-host results, a beta blocked by a
disabled session lock, three channels and two recorded deployment jobs. It is
sample data, never presented as a real organization, and the demo builder never
writes over a real console state.

## What is not implemented

- **No ISO generation.** The artifact is a reproducible specification identity
  and a build record, not a bootable file.
- **No boot, installation, partition or package execution.** Those checks stay
  "Not run" until a build host records them.
- **No cryptography.** The console neither signs nor verifies; it records a
  verified signature produced elsewhere.
- **No deployment transport.** USB, network, PXE, bulk software and
  configuration synchronization are job records with recorded progress.
- **No hardware compatibility test.** Profiles are declared minima; no machine
  here was used to confirm them.
- **No identity-provider sign-in.** Enrollment configuration is validated
  structurally; no SSO/LDAP/SAML login was tested.
- **No Linux host.** Device-side enforcement of the specification, the real
  AetherOS installer and the image pipeline are unverified in this environment.
