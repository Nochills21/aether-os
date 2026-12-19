#!/usr/bin/env bash
# Aether AI test suite. Runs on any host with Python 3.11+; no Linux required
# for the control-plane tests, which is why the security logic lives there.
set -uo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 2

PY=""
for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1 &&
        "$candidate" -c 'import tomllib' >/dev/null 2>&1; then
        PY="$candidate"; break
    fi
done
[ -n "$PY" ] || { echo "run-tests: Python 3.11+ required" >&2; exit 2; }

echo "== unit + integration =="
"$PY" -m unittest discover -s tests -t tests -v
status=$?

echo
echo "== control-plane memory =="
"$PY" scripts/measure-control-plane.py
mem=$?

echo
if [ "$status" -eq 0 ] && [ "$mem" -eq 0 ]; then
    echo "run-tests: PASS"
    exit 0
fi
echo "run-tests: FAIL (tests=$status memory=$mem)"
exit 1
