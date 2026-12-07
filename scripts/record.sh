#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh TARGET
#
# Each target runs oracle/recorders/<target>.php in the oracle image and
# writes its JSON to crates/monolog/tests/data/<target>.json. Set
# PHP_BIN to run another PHP instead (say which version in the commit).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
target=${1:?usage: scripts/record.sh TARGET}
recorder=oracle/recorders/$target.php
[[ -f $recorder ]] || { echo "no recorder $recorder" >&2; exit 2; }
out=crates/monolog/tests/data/$target.json
if [[ -n ${PHP_BIN:-} ]]; then
  "$PHP_BIN" "$recorder" > "$out"
else
  docker compose -f oracle/compose.yaml run --rm -T php "$recorder" > "$out"
fi
echo "wrote $out"
