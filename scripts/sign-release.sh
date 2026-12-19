#!/usr/bin/env bash
# Sign or verify an AetherOS release ISO with the Ed25519 release key.
#
# Usage:
#   scripts/sign-release.sh sign ISO --key PRIVATE_KEY [--sig FILE]
#   scripts/sign-release.sh verify ISO --pub PUBLIC_KEY [--sig FILE]
#
# The signature is detached (default: ISO.sig). The private key stays on the
# signing host and is never written to the repository.
set -euo pipefail

usage() { sed -n '2,9p' "$0"; }
die() { printf 'sign-release: ERROR: %s\n' "$*" >&2; exit 1; }

command=""
if [ $# -gt 0 ]; then
    command="$1"
    shift
fi
case "$command" in
    sign|verify) ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac
[ $# -gt 0 ] || { usage >&2; exit 2; }
FILE="$1"
shift

KEY=""
PUB=""
SIG=""
while [ $# -gt 0 ]; do
    case "$1" in
        --key) [ $# -ge 2 ] || die "--key needs a file"; KEY="$2"; shift 2 ;;
        --pub) [ $# -ge 2 ] || die "--pub needs a file"; PUB="$2"; shift 2 ;;
        --sig) [ $# -ge 2 ] || die "--sig needs a file"; SIG="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[ -f "$FILE" ] || die "ISO or file not found: $FILE"
command -v openssl >/dev/null 2>&1 || die "openssl is required"
SIG="${SIG:-$FILE.sig}"

if [ "$command" = "sign" ]; then
    [ -n "$KEY" ] || die "--key PRIVATE_KEY is required"
    [ -z "$PUB" ] || die "use --key for sign; --pub is for verify"
    [ -f "$KEY" ] || die "private key not found: $KEY"
    openssl pkeyutl -sign -rawin -inkey "$KEY" -in "$FILE" -out "$SIG"
    chmod 644 "$SIG"
    echo "release-sign: SIGNED $FILE -> $SIG"
else
    [ -n "$PUB" ] || die "--pub PUBLIC_KEY is required"
    [ -f "$PUB" ] || die "public key not found: $PUB"
    [ -f "$SIG" ] || die "signature not found: $SIG"
    if openssl pkeyutl -verify -rawin -pubin -inkey "$PUB" -in "$FILE" -sigfile "$SIG" >/dev/null 2>&1; then
        echo "release-sign: PASS $FILE matches $SIG"
    else
        echo "release-sign: FAIL signature does not verify for $FILE" >&2
        exit 1
    fi
fi
