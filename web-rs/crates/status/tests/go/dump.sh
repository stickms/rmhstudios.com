#!/usr/bin/env bash
# Writes what go-services' status handlers answer for four made-up states, then holds rmh-status to it
# (tests/parity.rs). The Go code is copied aside and its clock held still there; nothing in go-services changes.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
web="$(cd "$here/../../../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp -r "$web/../go-services/." "$work/go"
mkdir "$work/dumps"
cd "$work/go/internal/status"
sed -i 's/time\.Now()/testNow()/g; s/time\.Since(/testSince(/g' ./*.go
cat > zz_clock.go <<'GO'
package status

import "time"

var fixedNow time.Time

func testNow() time.Time {
	if !fixedNow.IsZero() {
		return fixedNow
	}
	return time.Now()
}
func testSince(t time.Time) time.Duration { return testNow().Sub(t) }
GO
echo 'var _ = time.Second' >> persist.go
cp "$here/dump_test.go.txt" zz_dump_test.go
DUMP_DIR="$work/dumps" go test -count=1 -run TestDumpScenarios .
cd "$web"
STATUS_PARITY_DIR="$work/dumps" cargo test --locked -p site-status --test parity -- --nocapture
