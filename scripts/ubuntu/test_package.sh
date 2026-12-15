#!/usr/bin/env bash
# Exercise real dpkg events as an unprivileged user in an empty package root.
set -euo pipefail
umask 022
[[ $(id -u) != 0 ]]
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
root=$tmp/isolated
mkdir -p "$root/var/lib/dpkg/updates" "$tmp/full/DEBIAN" "$tmp/full/usr/lib/chatgpt/resources"
touch "$root/var/lib/dpkg/status"
node=$(command -v node || printf /usr/lib/chatgpt/resources/node)
cp -L "$node" "$tmp/full/usr/lib/chatgpt/resources/node"
binary=$root/usr/lib/chatgpt/resources/webview.asar
state=$root/var/lib/cc-switch-ai-lab/status.json
dpkg_isolated() {
    dpkg --root="$root" --force-not-root --force-script-chrootless --log="$tmp/transactions" --force-bad-path "$@" 2>"$tmp/log" ||
      { cat "$tmp/log"; return 1; }
}
chatgpt() {
    printf 'Package: chatgpt\nVersion: %s\nMaintainer: Test <test@example.invalid>\nArchitecture: amd64\nDescription: Isolated fixture\n' "$1" >"$tmp/full/DEBIAN/control"
    input=$tmp/full/usr/lib/chatgpt/resources/webview.asar
    if [[ -n ${TEST_STOCK_ASAR:-} && $1 == 1 ]]; then
        cp "$TEST_STOCK_ASAR" "$input"
    elif [[ $1 == 3 ]]; then
        printf 'incompatible client fixture' >"$input"
    else
        python3 -B "$here/test_effort.py" fixture "$input" "$1"
    fi
    dpkg-deb --root-owner-group -Znone --build "$tmp/full" "$tmp/client.deb" >/dev/null
    dpkg_isolated -i "$tmp/client.deb"
}
# Real dependency resolution is needed for pending triggers. This stub is
# installed only inside the disposable dpkg root and has no executable files.
mkdir -p "$tmp/deps/DEBIAN"
cat >"$tmp/deps/DEBIAN/control" <<'DEB'
Package: fixture-runtime
Version: 1
Architecture: amd64
Maintainer: Test <test@example.invalid>
Provides: libssl3t64, libayatana-appindicator3-1, libwebkit2gtk-4.1-0, libgtk-3-0, python3 (= 3.12.3)
Description: Test-only dependency metadata
DEB
dpkg-deb --root-owner-group --build "$tmp/deps" "$tmp/runtime.deb" >/dev/null
dpkg_isolated -i "$tmp/runtime.deb" "$1"
grep -q '"absent"' "$state"
DPKG_ROOT="$root" python3 -I -B "$root/usr/lib/cc-switch-ai-lab/effort.py" enable
chatgpt 1
grep -q '"adapted"' "$state"
if [[ -n ${TEST_STOCK_ASAR:-} ]]; then
    echo "1a119f227c533917a7528129ee14cd0bf858fb4ef32df9a6ceae198e45e3f9e9  $binary" | sha256sum -c -
fi
chatgpt 2
grep -q '"adapted"' "$state"
grep -aq astraPersistent "$binary"
chatgpt 3
grep -q '"skipped"' "$state"
cmp "$input" "$binary"
chatgpt 4
grep -q '"adapted"' "$state"
dpkg_isolated --purge cc-switch
cmp "$input" "$binary"
test ! -e "$state"
echo 'dpkg: install, upgrade, incompatible update, recovery and restore passed'
