#!/usr/bin/env bash
# Release gate: local operations work with networking disabled, and a network operation fails.
# macOS uses sandbox-exec; Linux uses an unprivileged network namespace (unshare -rn).
#   scripts/offline-check.sh [path/to/8ball]     (default: target/release/8ball)
set -euo pipefail
cd "$(dirname "$0")/.."
BIN="${1:-target/release/8ball}"
[ -x "$BIN" ] || { echo "build first: cargo build --release -p eightball-cli" >&2; exit 2; }
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

if [ "$(uname)" = "Darwin" ]; then
  offline() { sandbox-exec -p '(version 1)(allow default)(deny network*)' "$@"; }
elif unshare -rn true 2>/dev/null; then
  offline() { unshare -rn "$@"; }
else
  # Ubuntu 24.04 restricts unprivileged namespaces; enter one as root, then drop back.
  offline() { sudo -n unshare -n -- sudo -n -u "$(id -un)" --preserve-env=HOME,XDG_CACHE_HOME "$@"; }
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# Local operations must not try to download models; keep caches out of the user's home.
export HOME="$WORK/home" XDG_CACHE_HOME="$WORK/cache"
mkdir -p "$HOME"

pass=0
check() {
  local name="$1"; shift
  if offline "$@" >"$WORK/out.txt" 2>&1; then
    pass=$((pass + 1)); echo "ok    $name"
  else
    echo "FAIL  $name"; sed 's/^/      /' "$WORK/out.txt"; exit 1
  fi
}

check "validate templates"   "$BIN" validate --strict templates/futura-apartments.8ball.yaml templates/spare-parts.8ball.yaml
check "simulate"              "$BIN" run templates/futura-apartments.8ball.yaml --trials 2000 --seed 1
check "forecast-backed model" "$BIN" run templates/airline-capacity.8ball.yaml --trials 500
check "optimize"              "$BIN" optimize templates/segment-pricing.8ball.yaml --max-candidates 40
check "panel backtest"        "$BIN" forecast templates/data/store-sales.csv --id store --horizon 3 --backtest-length 6
check "reconcile"             "$BIN" reconcile templates/reconcile-shops.json
check "hierarchy forecast"    "$BIN" forecast-hierarchy templates/data/region-product-sales.csv --keys region,product --crossed --horizon 3 --paths 200
check "hierarchy-backed model" "$BIN" run templates/shop-hierarchy-plan.8ball.yaml --trials 500
check "classify"              "$BIN" classify templates/data/spare-parts.csv --id month
check "decision table"        "$BIN" decision-table templates/inventory-order.8ball.yaml --vars order_qty --output profit --points 3 --trials 200
check "report"                "$BIN" report templates/vision-research.8ball.yaml --output "$WORK/report.html"
check "mcp handshake"         sh -c "printf '%s\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}' | '$BIN' mcp | grep -q protocolVersion"

# The sandbox must actually block the network, or the checks above prove nothing.
if offline "$BIN" fetch --out "$WORK/gdp.csv" world-bank US NY.GDP.MKTP.CD >"$WORK/out.txt" 2>&1; then
  echo "FAIL  network fetch succeeded inside the sandbox"; exit 1
fi
echo "ok    network fetch is blocked inside the sandbox"
echo "$pass local checks passed with networking disabled"
