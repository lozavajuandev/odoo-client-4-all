#!/bin/sh
# Runs the self-test as a bundled app, because macOS does not give the keyboard
# to a bare executable. Then runs it again without our corrections to show
# that they are still needed.
set -eu
cd "$(dirname "$0")/.."

(cd app && npx --yes @tauri-apps/cli@2.13.1 build --debug --bundles app --features selftest)
app=target/debug/bundle/macos/Ohdoo.app
out=$(mktemp)
pictures=$PWD/target/pictures
mkdir -p "$pictures"

run() {
    : >"$out"
    open -n -W --stdout "$out" --stderr "$out" --env "SELFTEST_STRICT=${SELFTEST_STRICT:-}" "$@" "$app" &
    opened=$!
    for _ in $(seq 300); do
        grep -q ' passed, ' "$out" && break
        sleep 1
    done
    kill "$opened" 2>/dev/null || true
    cat "$out"
}

run --env "SELFTEST_PICTURES=$pictures"
grep -q ' 0 failed, ' "$out" || exit 1

echo "--- without the corrections ---"
run --env SELFTEST_WITHOUT_CORRECTIONS=1
for check in 'arrow keys only move' 'leaving the instance opens' 'Cmd+K and Cmd+S' \
    'a page can save its work'; do
    grep -q "FAIL  $check" "$out" ||
        echo "::warning::The correction behind '$check' may no longer be needed"
done
