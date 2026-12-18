#!/bin/sh
# Network-fault harness (plan.md Sprint 4 AC):
# download through Toxiproxy at RATE_KB KB/s while the link drops for DROP_FOR
# seconds every DROP_EVERY seconds; optional `tc netem` latency/loss (Linux, sudo).
#
#   ./scripts/netfault.sh                       # 4 MiB, 50 KB/s, drop every 60 s
#   SIZE=1048576 DROP_EVERY=10 ./scripts/netfault.sh
#   NETEM=1 ./scripts/netfault.sh               # Linux CI: + 50±10 ms delay, 0.5 % loss
set -eu
cd "$(dirname "$0")/.."

SIZE=${SIZE:-4194304}
RATE_KB=${RATE_KB:-50}
CONNS=${CONNS:-2}
DROP_EVERY=${DROP_EVERY:-60}
DROP_FOR=${DROP_FOR:-3}
NETEM=${NETEM:-0}
API_PORT=${API_PORT:-8474}
LISTEN_PORT=${LISTEN_PORT:-18474}

WORK=$(mktemp -d)
PIDS=""
cleanup() {
  for p in $PIDS; do kill "$p" 2>/dev/null || true; done
  if [ "$NETEM" = 1 ]; then sudo tc qdisc del dev lo root 2>/dev/null || true; fi
  rm -rf "$WORK"
}
trap cleanup EXIT INT TERM

echo "==> build"
cargo build -q --release -p rafaga-cli -p rafaga-testkit --bins

echo "==> test server ($SIZE bytes)"
target/release/rafaga-testserver --size "$SIZE" --seed 7 > "$WORK/server.out" &
PIDS="$PIDS $!"
for _ in $(seq 50); do grep -q READY "$WORK/server.out" 2>/dev/null && break; sleep 0.1; done
read -r _ PORT SHA < "$WORK/server.out"

echo "==> toxiproxy: ${RATE_KB} KB/s link shared by $CONNS connections"
toxiproxy-server -port "$API_PORT" > "$WORK/toxiproxy.log" 2>&1 &
PIDS="$PIDS $!"
export TOXIPROXY_URL="http://127.0.0.1:$API_PORT"
for _ in $(seq 50); do toxiproxy-cli list >/dev/null 2>&1 && break; sleep 0.1; done
toxiproxy-cli create --listen "127.0.0.1:$LISTEN_PORT" --upstream "127.0.0.1:$PORT" rafaga >/dev/null
# The bandwidth toxic applies per connection: split the link rate between them.
toxiproxy-cli toxic add -t bandwidth -a rate=$((RATE_KB / CONNS)) rafaga >/dev/null

if [ "$NETEM" = 1 ]; then
  echo "==> tc netem on lo: 50±10 ms delay, 0.5 % loss"
  sudo tc qdisc add dev lo root netem delay 50ms 10ms loss 0.5%
fi

echo "==> link drops: ${DROP_FOR}s every ${DROP_EVERY}s"
(
  while sleep "$DROP_EVERY"; do
    toxiproxy-cli toggle rafaga >/dev/null   # down: open connections cut, new ones refused
    echo "    link down"
    sleep "$DROP_FOR"
    toxiproxy-cli toggle rafaga >/dev/null   # up
    echo "    link up"
  done
) &
PIDS="$PIDS $!"

echo "==> download"
START=$(date +%s)
target/release/rafaga --data-dir "$WORK/data" --slow --infinite-retries -n "$CONNS" \
  add "http://127.0.0.1:$LISTEN_PORT/file.bin" -o "$WORK/out" 2>/dev/null
ELAPSED=$(( $(date +%s) - START ))

GOT=$(shasum -a 256 "$WORK/out/file.bin" 2>/dev/null || sha256sum "$WORK/out/file.bin")
GOT=${GOT%% *}
if [ "$GOT" = "$SHA" ]; then
  echo "PASS: ${SIZE} bytes in ${ELAPSED}s, SHA-256 matches"
else
  echo "FAIL: SHA-256 $GOT != $SHA" >&2
  exit 1
fi
