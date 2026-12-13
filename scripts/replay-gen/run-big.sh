#!/bin/bash
# Generate, score and delete in batches of <=500 screens, one reader config at a time (never in parallel).
#   run-big.sh <seed> <total> <config> [<config>...]      configs: vision, mirage, or vision:"extra flags"
#   env: GEN=tests-dir-prefix  START=first-index  BATCH=500  COOL=20  TRACK=app|<track name>  RES=results dir
# Results: $RES/<seed>-<track>-<config>.jsonl (append). Resumable: finished batches are listed in the .done file.
set -u
cd "$(dirname "$0")/../.."
SEED=$1; TOTAL=$2; shift 2
TRACK=${TRACK:-app}; BATCH=${BATCH:-500}; COOL=${COOL:-20}; START=${START:-0}; RES=${RES:-tests/replay-big/results}
GENSCRIPT=${GENSCRIPT:-scripts/replay-gen/make-replay-big.mjs}
mkdir -p "$RES"
B=${BIN:-./target/release/veil-replay}
flags() { case "$1" in
  vision) echo "--reader vision-accurate --tiles --fast";;
  mirage) echo "--reader mirage --fast";;
  *) echo "$1";; esac; }
wait_ok() { local st; while true; do st=$(~/.agents/bin/machine-ok 2>&1 | head -1); case "$st" in WAIT*) echo "machine-ok: $st; waiting 180s"; sleep 180;; *) break;; esac; done; }
for ((s=START; s<START+TOTAL; s+=BATCH)); do
  n=$BATCH; (( s+n > START+TOTAL )) && n=$((START+TOTAL-s))
  dir=tests/replay-big/$SEED/$TRACK-b$s
  todo=()
  for c in "$@"; do
    name=${c%%:*}; grep -qx "$s" "$RES/$SEED-$TRACK-$name.done" 2>/dev/null || todo+=("$c")
  done
  [ ${#todo[@]} -eq 0 ] && continue
  wait_ok
  [ -f "$dir/truth.json" ] || node $GENSCRIPT --seed "$SEED" --start "$s" --count "$n" --out "$dir" ${GENARGS:-} | tail -1
  for c in "${todo[@]}"; do
    name=${c%%:*}; extra=""; [[ "$c" == *:* ]] && extra=${c#*:}
    wait_ok
    out="$RES/$SEED-$TRACK-$name.jsonl"
    # drop a half-written batch from an interrupted run
    [ -f "$out" ] && python3 - "$out" "$s" "$n" <<'PY'
import sys,json,re
p,s,n=sys.argv[1],int(sys.argv[2]),int(sys.argv[3])
keep=[l for l in open(p) if not (s<=int(re.search(r's(\d{6})',json.loads(l)["file"]).group(1))<s+n)]
open(p,'w').writelines(keep)
PY
    $B "$dir" $(flags "${c%%:*}") $extra --jsonl "$out" --quiet | grep -E "^(recall|reader)" | sed "s/^/[$SEED $TRACK $name b$s] /"
    echo "$s" >> "$RES/$SEED-$TRACK-$name.done"
    sleep "$COOL"
  done
  rm -rf "$dir"
done
