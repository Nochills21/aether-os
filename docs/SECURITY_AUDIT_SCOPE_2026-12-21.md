# AetherOS security audit — scope (21 December 2026)

Run: `prj_2e1b7ef29440bd7c283d` (Convio security audit, stages 1-5)
Repository: `https://github.com/Nochills21/aether-os.git`
Branch: `mission/aether-os-2026-12`
Baseline commit: `8cef926`

## Scope decided in recommended mode

The user asked for a complete AetherOS production mission and instructed that
the Convio workflow be followed. Convio selected a five-stage security audit.

- **Code in scope:** the local AetherOS checkout, including the Rust shell
  (`shell/`), the `aether-connect` service (`services/aether-connect/`),
  installer, rescue, session and build scripts (`build/`, `scripts/`), system
  and packaging configuration, CI workflows, tests and dependency lock files.
- **Build/release artefacts in scope:** tracked release scripts, signing
  helpers and configuration. Existing large binary artefacts and generated
  caches are not re-scanned byte by byte unless a finding requires it.
- **AI components:** inside the repository boundary only for review. They are
  protected by the mission's non-modification rule (with the stated Tasky
  exception); the audit records their boundaries and does not edit them.
- **Local environment in scope:** this Windows checkout and its Git history.
- **Deployed URLs / production services:** none known, none configured for
  this checkout and none in scope. The project has no hosted backend in this
  repository. No URL is tested.
- **Ownership:** the repository remote is under the user's GitHub account
  (`Nochills21/aether-os`) and the user asked for changes to it; ownership of
  this checkout is confirmed for audit and source fixes. The attached
  `Morrow-main.zip` is a third-party-style reference archive outside the
  product tree; its ownership was not confirmed and it is treated as untrusted
  data. It is not extracted into the repository and is not part of the
  product scope. It contains cookie-named files, so they are not copied,
  logged or used as credentials.
- **Excluded local-only data:** `tmp/` (untracked local VM data),
  `.cloud-attachments/` (uploaded reference archive), build caches and
  `shell/target/`, `ai/.runtime/` and virtual-machine images. These are not
  committed or shipped.

## Concerns and compliance

- No formal PCI, SOC 2 or GDPR programme was stated. Privacy, data
  minimisation and secret handling are reviewed as general security concerns.
- Known context from earlier work: the project's own `SECURITY-REVIEW.md`
  records earlier B9/B10 findings and some residuals (for example `snow 0.10.0`,
  `curve25519-dalek`, unmaintained crates, live-media trust model, hardware not
  tested). This audit checks the current tree rather than assuming those
  results still hold.
- Production-readiness risks relevant to this run: unauthenticated local or
  network surfaces, privileged application flows, secret leakage, shell/update
  trust, supply chain and release integrity. Hardware, Secure Boot/MOK and
  physical-device tests are unavailable here and will be marked NOT TESTED.
- The user's mission asks for no absolute security guarantee; findings are
  evidence-based and no runtime behaviour is claimed unless it was run.

## Limits

Nothing in this audit authorises access to systems outside this checkout.
No destructive live-disk, network or production operations are performed.
