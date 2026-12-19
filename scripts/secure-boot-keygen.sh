#!/usr/bin/env bash
# Generate AetherOS Secure Boot MOK and release signing keys.
#
# The keys are created under --out (or AETHER_SIGNING_DIR). They are never
# committed to the repository. The MOK key signs AetherOS EFI artifacts and is
# enrolled with mokutil; the Ed25519 release key signs a built ISO (detached).
#
# Usage: scripts/secure-boot-keygen.sh --out DIR [--force]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${AETHER_SIGNING_DIR:-}"
FORCE=0

usage() { sed -n '2,9p' "$0"; }

while [ $# -gt 0 ]; do
    case "$1" in
        --out)
            [ $# -ge 2 ] || { echo "secure-boot-keygen: --out needs a directory" >&2; exit 2; }
            OUT="$2"
            shift 2
            ;;
        --force) FORCE=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "secure-boot-keygen: unknown argument: $1" >&2; exit 2 ;;
    esac
done

die() { printf 'secure-boot-keygen: ERROR: %s\n' "$*" >&2; exit 1; }

[ -n "$OUT" ] || die "choose a key directory with --out DIR or AETHER_SIGNING_DIR"
command -v openssl >/dev/null 2>&1 || die "openssl is required"
case "$OUT" in
    "$ROOT"/*) die "refusing to write private keys inside the repository: $OUT" ;;
esac
mkdir -p "$OUT"
chmod 700 "$OUT"

MOK_KEY="$OUT/aetheros-mok.key"
MOK_CRT="$OUT/aetheros-mok.crt"
MOK_DER="$OUT/aetheros-mok.der"
REL_KEY="$OUT/aetheros-release.key"
REL_PUB="$OUT/aetheros-release.pub"

if [ "$FORCE" -eq 0 ]; then
    for f in "$MOK_KEY" "$MOK_CRT" "$MOK_DER" "$REL_KEY" "$REL_PUB"; do
        [ ! -e "$f" ] || die "key file already exists (use --force to replace): $f"
    done
fi

umask 077
# X.509 code-signing certificate for UEFI/MOK use. RSA-3072 is accepted by
# shim and OVMF; the private key is mode 0600. A config file avoids -subj's
# leading slash, which MSYS/Git Bash would rewrite as a Windows path.
MOK_CNF="$OUT/.mok-openssl.cnf"
cat > "$MOK_CNF" <<'EOF'
[req]
distinguished_name = dn
x509_extensions = v3
prompt = no

[dn]
C = US
O = AetherOS Project
CN = AetherOS Secure Boot MOK 2026

[v3]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature
extendedKeyUsage = codeSigning
subjectKeyIdentifier = hash
EOF
openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 3650 \
    -keyout "$MOK_KEY" -out "$MOK_CRT" -config "$MOK_CNF" >/dev/null 2>&1
rm -f "$MOK_CNF"
openssl x509 -in "$MOK_CRT" -outform DER -out "$MOK_DER"

# Ed25519 key for detached release-image signatures.
openssl genpkey -algorithm ED25519 -out "$REL_KEY"
openssl pkey -in "$REL_KEY" -pubout -out "$REL_PUB"

chmod 600 "$MOK_KEY" "$REL_KEY"
chmod 644 "$MOK_CRT" "$MOK_DER" "$REL_PUB"

echo "secure-boot-keygen: keys written to $OUT"
echo "  MOK certificate (PEM): $MOK_CRT"
echo "  MOK certificate (DER): $MOK_DER"
echo "  release public key:    $REL_PUB"
openssl x509 -in "$MOK_CRT" -noout -fingerprint -sha256 | sed 's/^/  /'
echo "Keep the .key files off the repository and in protected storage."
