#!/bin/bash
# Run named Vision configs one after another over one tuning dir and print a one-line summary each.
#   tune.sh <dir> <out-prefix> name=binary:"flags" ...
cd "$(dirname "$0")/../.."
DIR=$1; PRE=$2; shift 2
for spec in "$@"; do
  name=${spec%%=*}; rest=${spec#*=}; bin=${rest%%:*}; flags=${rest#*:}
  while [[ $(~/.agents/bin/machine-ok 2>&1 | head -1) == WAIT* ]]; do sleep 120; done
  rm -f "$PRE-$name.jsonl"
  $bin "$DIR" --reader vision-accurate --tiles --fast $flags --jsonl "$PRE-$name.jsonl" --quiet > /dev/null
  node scripts/replay-gen/score-big.mjs "$PRE-$name.jsonl" --title "$name" | grep -E "^###|recall, without|false blurs|ms/screen" | tr '\n' ' '; echo
  sleep 15
done
