#!/usr/bin/env bash
# Every check that does not need Linux, a guest or a build host.
# This is the gate that runs on a developer machine and in CI before the ISO
# build; scripts/build-iso.sh calls it as its first stage.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fails=0
skips=0
passes=0

pass() { passes=$((passes + 1)); printf 'PASS  %s\n' "$*"; }
fail() { fails=$((fails + 1)); printf 'FAIL  %s\n' "$*"; }
skip() { skips=$((skips + 1)); printf 'SKIP  %s\n' "$*"; }

PY=""
for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1 &&
        "$candidate" -c 'import tomllib' >/dev/null 2>&1; then
        PY="$candidate"; break
    fi
done

# 1. unit tests -------------------------------------------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_contrast.py" 2>&1); then
        pass "unit: contrast maths ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "unit: contrast maths"; printf '%s\n' "$out" | tail -20
    fi
else
    skip "unit: contrast maths (no Python 3.11+)"
fi

if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_materials.py" 2>&1); then
        pass "unit: Aether Flow materials ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "unit: Aether Flow materials"; printf '%s
' "$out" | tail -20
    fi
else
    skip "unit: Aether Flow materials (no Python 3.11+)"
fi

if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_state_persistence.py" 2>&1); then
        pass "unit: state survives restart ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "unit: state survives restart"; printf '%s
' "$out" | tail -20
    fi
else
    skip "unit: state survives restart (no Python 3.11+)"
fi

# 1b. bootstrap package resolution (sources the real script) ---------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_bootstrap.py" 2>&1); then
        pass "unit: bootstrap package resolution ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "unit: bootstrap package resolution"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "bootstrap package resolution (no Python 3.11+)"
fi

# 1b-bis. clean clone boot configuration ------------------------------------
if [ -n "$PY" ] && command -v git >/dev/null 2>&1; then
    if out=$("$PY" "$ROOT/tests/test_tracked_assets.py" 2>&1); then
        pass "git: boot assets survive a clean clone ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "git: boot assets missing from a clean clone"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "git: clean-clone boot assets (no Python 3.11+ or git)"
fi

# 1b-ter. master blueprint truth --------------------------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_blueprint.py" 2>&1); then
        pass "docs: master blueprint truth ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "docs: master blueprint truth"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "master blueprint (no Python 3.11+)"
fi

# 1b-quater. Linux integration map and health readers -----------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_linux_integration.py" 2>&1); then
        pass "linux: integration map and health readers ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "linux: integration map and health readers"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "linux integration (no Python 3.11+)"
fi

# 1c. theme generator -------------------------------------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_theme_generator.py" 2>&1); then
        pass "unit: theme generator ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "unit: theme generator"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "theme generator (no Python 3.11+)"
fi

# 1d. layout proofs ---------------------------------------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_design_renders.py" 2>&1); then
        pass "design: layout proofs current ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "design: layout proofs"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "design: layout proofs (no Python 3.11+)"
fi

# 1e. the running shell ------------------------------------------------------ #
# Widget code may not carry colour literals, the shell's own --audit must report
# AA pairs, and the committed live captures must match their names. The cargo
# unit tests only run where a Rust toolchain exists.
export PATH="${AETHER_TOOLCHAIN:-$HOME/AppData/Local/aether-toolchain}/mingw64/bin:$HOME/.cargo/bin:$PATH"
if command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/shell/Cargo.toml" ]; then
    if out=$(cargo test --quiet --manifest-path "$ROOT/shell/Cargo.toml" 2>&1); then
        pass "shell: token tests ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "shell: token tests"; printf '%s\n' "$out" | tail -30
    fi
else
    skip "shell: token tests (no cargo)"
fi
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_shell_tokens.py" 2>&1); then
        pass "shell: no colour literals, captures sized ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "shell: token drift"; printf '%s\n' "$out" | tail -30
    fi
else
    skip "shell: token drift (no Python 3.11+)"
fi

# 1f. synthetic-input desktop interactions -----------------------------------
SHELL_BIN="$ROOT/shell/target/release/aether-shell.exe"
if [ ! -x "$SHELL_BIN" ] && [ -x "$ROOT/shell/target/release/aether-shell" ]; then
    SHELL_BIN="$ROOT/shell/target/release/aether-shell"
fi
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_interactions.py" 2>&1); then
        pass "shell: synthetic desktop interactions ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "shell: synthetic desktop interactions"
        printf '%s\n' "$out" | tail -40
    fi
elif [ ! -x "$SHELL_BIN" ]; then
    skip "shell: synthetic desktop interactions (release binary not built)"
else
    skip "shell: synthetic desktop interactions (no Python 3.11+)"
fi

# 1g. store self-test --------------------------------------------------------
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_store.py" 2>&1); then
        pass "store: self-test ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "store: self-test"
        printf '%s
' "$out" | tail -20
    fi
else
    skip "store: self-test (no Python 3.11+ or release binary)"
fi

# 1h. recovery self-test -----------------------------------------------------
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_recovery.py" 2>&1); then
        pass "recovery: self-test ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "recovery: self-test"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "recovery: self-test (no Python 3.11+ or release binary)"
fi

# 1h-ter. AetherOS Rescue offline environment --------------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_rescue.py" 2>&1); then
        pass "rescue: offline environment ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "rescue: offline environment"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "rescue: offline environment (no Python 3.11+)"
fi

# 1h-bis. release artifact set -----------------------------------------------
if command -v cargo >/dev/null 2>&1 || [ -x "$HOME/.cargo/bin/cargo" ]; then
    if out=$(bash "$ROOT/scripts/check-release-artifacts.sh" 2>&1); then
        pass "release: the artifact set carries no test-only stub"
    else
        fail "release: a test-only stub is in the artifact set"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "release: artifact set (no cargo)"
fi

# 1i. hardware self-test -----------------------------------------------------
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_hardware.py" 2>&1); then
        pass "hardware: self-test ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "hardware: self-test"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "hardware: self-test (no Python 3.11+ or release binary)"
fi

# 1j. power self-test -------------------------------------------------------
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_power.py" 2>&1); then
        pass "power: self-test ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "power: self-test"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "power: self-test (no Python 3.11+ or release binary)"
fi

# 1k. connect self-test ------------------------------------------------------
if [ -n "$PY" ] && [ -x "$SHELL_BIN" ]; then
    if out=$("$PY" "$ROOT/tests/test_connect.py" 2>&1); then
        pass "connect: self-test ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "connect: self-test"
        printf '%s
' "$out" | tail -20
    fi
else
    skip "connect: self-test (no Python 3.11+ or release binary)"
fi

# 1k-bis. installer, persistence and Calamares configuration ----------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_install.py" 2>&1); then
        pass "install: installer, persistence, Calamares config ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "install: installer, persistence, Calamares config"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "install: installer checks (no Python 3.11+)"
fi

# 1k-ter. Secure Boot signing and release signature --------------------------
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/test_secure_boot.py" 2>&1); then
        pass "secure-boot: signing tools, keys and release signature ($(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'ok'))"
    else
        fail "secure-boot: signing tools, keys and release signature"
        printf '%s\n' "$out" | tail -30
    fi
else
    skip "secure-boot signing checks (no Python 3.11+)"
fi

# 2. design lint ------------------------------------------------------------
if [ -n "$PY" ]; then
    if out=$(bash "$ROOT/scripts/lint-design.sh" 2>&1); then
        pass "design: $(printf '%s' "$out" | grep '^lint-design:' || echo tokens valid)"
    else
        fail "design: theme.toml violates the token contract"
        printf '%s\n' "$out" | grep '^FAIL' || true
    fi
else
    skip "design lint (no Python 3.11+)"
fi

# 2b. Aether AI suite -------------------------------------------------------
if [ -n "$PY" ] && [ -d "$ROOT/ai/aether_ai" ]; then
    if out=$("$PY" -m unittest discover -s "$ROOT/ai/tests" -t "$ROOT/ai/tests" -v 2>&1); then
        pass "ai: $(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'aether_ai ok')"
        ai_skipped=$(printf '%s' "$out" | grep -oE 'skipped=[0-9]+' | grep -oE '[0-9]+' || true)
        if [ "${ai_skipped:-0}" -gt 0 ] 2>/dev/null; then
            symlink_lines=$(printf '%s\n' "$out" | grep -F "skipped 'symlinks unavailable on this host'" || true)
            runtime_lines=$(printf '%s\n' "$out" | grep -F "skipped 'real llama.cpp runtime not fetched" || true)
            symlink_count=$(printf '%s\n' "$symlink_lines" | grep -c . || true)
            runtime_count=$(printf '%s\n' "$runtime_lines" | grep -c . || true)
            other_count=$((ai_skipped - symlink_count - runtime_count))
            symlink_names=$(printf '%s\n' "$symlink_lines" | sed -E 's/^.*\(([^()]*)\) \.\.\. skipped .*/\1/' | sort | paste -sd ',' - | sed 's/,/, /g')
            runtime_names=$(printf '%s\n' "$runtime_lines" | sed -E 's/^.*\(([^()]*)\) \.\.\. skipped .*/\1/' | sort | paste -sd ',' - | sed 's/,/, /g')
            if [ "$runtime_count" -eq 0 ] && [ "$other_count" -eq 0 ]; then
                skip "ai: ${ai_skipped} symlink tests skipped (${symlink_names}): os.symlink needs SeCreateSymbolicLinkPrivilege on Windows, which this host does not grant; see docs/AETHER_AI_TESTS.md"
            else
                detail=""
                [ "$symlink_count" -gt 0 ] && detail="${symlink_count} symlink tests (${symlink_names}): os.symlink unavailable"
                [ "$runtime_count" -gt 0 ] && detail="${detail:+${detail}; }${runtime_count} real-runtime tests (${runtime_names}): real llama.cpp runtime not fetched (python ai/scripts/fetch-runtime.py)"
                [ "$other_count" -gt 0 ] && detail="${detail:+${detail}; }${other_count} other skipped tests"
                skip "ai: ${ai_skipped} tests skipped (${detail}); see docs/AETHER_AI_TESTS.md"
            fi
        fi
    else
        fail "ai: aether_ai test suite"
        printf '%s\n' "$out" | tail -20
    fi
    if out=$("$PY" "$ROOT/ai/scripts/measure-control-plane.py" 2>&1); then
        pass "ai: $(printf '%s' "$out" | grep -E 'control-plane RSS' | tr -s ' ')"
    else
        fail "ai: control-plane memory measurement"
        printf '%s\n' "$out" | tail -5
    fi
else
    skip "ai tests (no Python 3.11+ or ai/ missing)"
fi

# 2c. AI CLI chat history, run explicitly so the gate shows it is collected --
if [ -n "$PY" ] && [ -d "$ROOT/ai/aether_ai" ]; then
    if out=$(cd "$ROOT/ai" && "$PY" -m unittest tests.test_cli_chat tests.test_cli_act 2>&1); then
        pass "ai: $(printf '%s' "$out" | grep -oE 'Ran [0-9]+ tests' || echo 'cli smoke ok') (cli smoke: chat history + act)"
    else
        fail "ai: cli smoke (chat history + act)"
        printf '%s\n' "$out" | tail -20
    fi
else
    skip "ai cli chat (no Python 3.11+ or ai/ missing)"
fi

# 2d. documented counts match the tree ---------------------------------------
# Every number the docs quote (tests, binaries, captures, proofs, ADRs, lint
# checks, roadmap paths, AI tests, interaction assertions) is recomputed here.
# A stale number fails the gate instead of shipping.
if [ -n "$PY" ]; then
    if out=$("$PY" "$ROOT/tests/check_counts.py" 2>&1); then
        pass "counts: $(printf '%s' "$out" | grep '^counts: PASS' || echo documented counts match)"
    else
        fail "counts: a documented number disagrees with the tree"
        printf '%s\n' "$out" | grep '^FAIL' >&2
    fi
else
    skip "counts (no Python 3.11+)"
fi

# 3. shell syntax on every script ------------------------------------------
mapfile -t scripts < <(find "$ROOT/scripts" "$ROOT/bench" "$ROOT/tests" \
    "$ROOT/build" "$ROOT/ai/scripts" -type f \( -name '*.sh' -o -name '*.hook.chroot' -o -name '*.hook.binary' -o -name 'config' -o -name 'aether-installer' -o -name 'aether-installer-launcher' \) 2>/dev/null)
syntax_ok=1
for f in "${scripts[@]}"; do
    if ! bash -n "$f" 2>/dev/null; then
        fail "syntax: $f"
        bash -n "$f" || true
        syntax_ok=0
    fi
done
[ "$syntax_ok" -eq 1 ] && pass "syntax: ${#scripts[@]} scripts parse"

# 4. shellcheck, when installed --------------------------------------------
if command -v shellcheck >/dev/null 2>&1; then
    if shellcheck -S warning "${scripts[@]}" 2>/dev/null; then
        pass "shellcheck: no warnings at severity warning"
    else
        fail "shellcheck: warnings found"
        shellcheck -S warning "${scripts[@]}" 2>&1 | head -40 || true
    fi
else
    skip "shellcheck (not installed: apt install shellcheck)"
fi

# 5. structural checks ------------------------------------------------------
required=(
    "design/theme.toml"
    "design/tokens-spec.md"
    "docs/ADR.md"
    "docs/THREAT_MODEL.md"
    "docs/AETHER_AI_SPEC.md"
    "docs/AETHER_STORE.md"
    "ARCHITECTURE.md"
    "MISSION_LOG.md"
    "build/live/auto/config"
    "build/live/config/package-lists/aether-core.list.chroot"
    "scripts/build-iso.sh"
    "scripts/bootstrap-debian.sh"
    "tests/test_bootstrap.py"
    "tests/test_store.py"
    "tests/test_recovery.py"
    "tests/test_hardware.py"
    "tests/test_power.py"
    "tests/test_connect.py"
    "scripts/generate-theme.py"
    "tests/test_theme_generator.py"
    "scripts/vm-run.sh"
    "docs/RUNBOOK_BUILD_HOST.md"
    "docs/AETHER_RECOVERY.md"
    "docs/AETHER_HARDWARE.md"
    "docs/AETHER_POWER.md"
    "docs/AETHER_CONNECT.md"
    "bench/bench-idle.sh"
    "ai/aether_ai/broker.py"
    "ai/aether_ai/tools.py"
    "docs/AETHER_AI_ARCHITECTURE.md"
    "docs/AETHER_AI_SECURITY.md"
    "docs/AETHER_AI_TESTS.md"
    "ai/packaging/apparmor/usr.bin.aether-ai"
    "Aether_OS_Master_Build_Blueprint.md"
    "tests/test_blueprint.py"
    "docs/LINUX_INTEGRATION.md"
    "tests/test_linux_integration.py"
    "scripts/qa-linux-integration.sh"
    "build/live/config/includes.chroot/usr/bin/aether-rescue"
    "build/live/config/includes.chroot/etc/systemd/system/aether-rescue.service"
    "build/live/config/includes.chroot/etc/systemd/system/greetd.service.d/60-aether-rescue.conf"
    "build/live/config/hooks/live/0300-aether-rescue.hook.binary"
    "tests/test_rescue.py"
    "build/live/config/hooks/live/0400-aether-persistence.hook.binary"
    "build/live/config/includes.chroot/usr/bin/aether-installer"
    "build/live/config/includes.chroot/usr/bin/aether-installer-launcher"
    "build/live/config/includes.chroot/etc/calamares/settings.conf"
    "docs/INSTALL.md"
    "tests/test_install.py"
    "tests/test_no_kiln_klim.py"
    "scripts/qa-install.sh"
    "scripts/qa_install_driver.py"
    "scripts/secure-boot-keygen.sh"
    "scripts/sign-release.sh"
    "scripts/check-secure-boot.sh"
    "scripts/sign-iso.sh"
    "scripts/qa-secure-boot.sh"
    "scripts/qa_secure_boot_driver.py"
    "tests/test_secure_boot.py"
    "docs/SECURE_BOOT_SIGNING.md"
)
missing=0
for rel in "${required[@]}"; do
    [ -e "$ROOT/$rel" ] || { fail "missing required file: $rel"; missing=1; }
done
[ "$missing" -eq 0 ] && pass "structure: ${#required[@]} required files present"

# 5b. excluded projects stay out of code -----------------------------------
if [ -n "$PY" ] && command -v git >/dev/null 2>&1; then
    if out=$("$PY" "$ROOT/tests/test_no_kiln_klim.py" 2>&1); then
        pass "scope: no excluded project name outside documentation"
    else
        fail "scope: excluded project name found outside documentation"
        printf '%s\n' "$out" | tail -20
    fi
elif [ -z "$PY" ]; then
    skip "scope: excluded project names (no Python 3.11+)"
else
    skip "scope: excluded project names (no git)"
fi

# 6. no secrets or TODO-success markers in shipped trees -------------------
if grep -rIn --exclude-dir=.git -E '(BEGIN [A-Z ]*PRIVATE KEY|api[_-]?key *= *"[A-Za-z0-9]{16,})' \
    "$ROOT/design" "$ROOT/scripts" "$ROOT/build" >/dev/null 2>&1; then
    fail "secrets: a private key or API key pattern is in the tree"
else
    pass "secrets: no key material in shipped trees"
fi

echo
printf 'run-all: %d passed, %d failed, %d skipped\n' "$passes" "$fails" "$skips"
[ "$fails" -eq 0 ] || exit 1
