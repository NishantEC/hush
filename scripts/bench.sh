#!/usr/bin/env bash
# Benchmark Hush's detector on the replay set and write docs/bench/RESULTS.md.
# What it measures, all on this machine with no network:
#   - time to check one screen (OCR + find values + redact), thorough and fast modes, 3 runs each
#   - model load time (cold start) and peak memory
#   - the same run with all networking blocked by the macOS sandbox
set -euo pipefail
cd "$(dirname "$0")/.."

RUNS=${RUNS:-3}
OUT=docs/bench
mkdir -p "$OUT"
cargo build --release --quiet --bin veil-replay
BIN=target/release/veil-replay
SET=tests/replay

per_screen() { # mode -> file of per-screen ms values
  local mode=$1 f=$OUT/.ms-$1
  : > "$f"
  for _ in $(seq "$RUNS"); do
    if [[ $mode == fast ]]; then "$BIN" "$SET" --fast; else "$BIN" "$SET"; fi \
      | awk '/ms lines=/ { sub("ms", "", $2); print $2 }' >> "$f"
  done
  echo "$f"
}

stats() { # file -> "n p50 p95 max mean"
  sort -n "$1" | awk '{ a[NR] = $1; s += $1 } END {
    p50 = a[int(NR * .50 + .5)]; p95 = a[int(NR * .95 + .5)]
    printf "%d %d %d %d %d", NR, p50, p95, a[NR], s / NR }'
}

THOROUGH=$(stats "$(per_screen thorough)")
FAST=$(stats "$(per_screen fast)")

# cold start: one screen, whole process, wall clock and peak memory
ONE=$(ls $SET/*.png | head -1 | xargs basename)
TIMING=$( { /usr/bin/time -l "$BIN" "$SET" --only "$ONE" > /dev/null; } 2>&1 )
WALL=$(awk '/real/ { print $1; exit }' <<< "$TIMING")
RSS=$(awk '/maximum resident set size/ { printf "%d", $1 / 1048576 }' <<< "$TIMING")
SCREEN_MS=$("$BIN" "$SET" --only "$ONE" | awk '/ms lines=/ { sub("ms", "", $2); print $2 }')

# offline proof: same run, networking denied
PROFILE=$(mktemp)
printf '(version 1)\n(allow default)\n(deny network*)\n' > "$PROFILE"
if { sandbox-exec -f "$PROFILE" "$BIN" "$SET" --fast || true; } | grep -q '^recall'; then OFFLINE="passed with networking blocked"; else OFFLINE="FAILED with networking blocked"; fi
rm -f "$PROFILE"

acc() { { "$@" || true; } | awk '/^recall/ { print $2, $3, $4, "·", $5, $6, $7, $8 }'; } # replay exits 1 on FAIL
RECALL="thorough $(acc "$BIN" "$SET") ; fast $(acc "$BIN" "$SET" --fast)"
read -r N P50 P95 MAX MEAN <<< "$THOROUGH"
read -r FN FP50 FP95 FMAX FMEAN <<< "$FAST"
SIZE=$(du -h target/release/veil-replay | cut -f1)

cat > "$OUT/RESULTS.md" <<EOF
# Hush benchmark

Machine: $(sysctl -n machdep.cpu.brand_string), load average $(sysctl -n vm.loadavg | tr -d "{}" | awk "{print \$1}") (1-min, at the end of the run), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB, macOS $(sw_vers -productVersion). CPU only.
Date: $(date +%F). Replay set: $(ls $SET/*.png | wc -l | tr -d ' ') screenshots (chat, email, editor, terminal, checkout, spreadsheet, docs; light and dark; 1512 and 1920 px wide).

| Mode | Screens timed | Median | p95 | Slowest | Mean |
|---|---|---|---|---|---|
| Thorough (default) | $N | ${P50} ms | ${P95} ms | ${MAX} ms | ${MEAN} ms |
| Fast | $FN | ${FP50} ms | ${FP95} ms | ${FMAX} ms | ${FMEAN} ms |

One screen = read every line of text, find the private values, pixelate them.

- Cold start (load the model + check one screen): ${WALL} s wall clock, of which the check itself took ${SCREEN_MS} ms.
- Peak memory: ${RSS} MB.
- Accuracy on the same set: ${RECALL}.
- Offline: the full run ${OFFLINE} (macOS sandbox, \`deny network*\`).

Reproduce: \`scripts/bench.sh\` (set RUNS=5 for more samples).
EOF
rm -f "$OUT"/.ms-*
cat "$OUT/RESULTS.md"
