#!/usr/bin/env bash
# Membangun paket .deb (butuh dependensi dari install-build-deps.sh).
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo-deb >/dev/null 2>&1 || cargo install cargo-deb --locked
cargo deb
echo
echo "Paket siap:"
ls -1 target/debian/*.deb
echo "Pasang dengan: sudo apt install ./target/debian/snapshot-manager_*.deb"
