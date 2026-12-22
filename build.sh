#!/usr/bin/env bash
# Build the port and put the module where the checks import it from.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/rust/ledger-round"

cargo build --release --locked --features python-module
target="${CARGO_TARGET_DIR:-target}"
for library in "$target/release/libledger_round.so" "$target/release/libledger_round.dylib"; do
  if [[ -f "$library" ]]; then
    # A new file, not a rewrite: macOS kills a process whose signed library changed in place.
    rm -f python/ledger_round/_native.abi3.so
    cp "$library" python/ledger_round/_native.abi3.so
    echo "built python/ledger_round/_native.abi3.so"
    exit 0
  fi
done
echo "no library in $target/release" >&2
exit 1
