#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh TARGET
#
# Each target runs oracle/recorders/<target>.php and writes its JSON under
# the crate's tests/data/. There are no recorders yet: add one with the
# first port that needs vectors.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
[[ -d upstream ]] || { echo "Fetch upstream first (scripts/fetch-upstream.sh)" >&2; exit 1; }
echo "no recorders yet" >&2
exit 2
