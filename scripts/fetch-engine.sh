#!/bin/zsh
# Download the pinned Cactus engine (static lib + header + license) and Mirage weights into vendor/.
# Everything is verified by sha256. Apache-2.0, see vendor/LICENSE.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p vendor
ENGINE=https://huggingface.co/Cactus-Compute/cactus/resolve/7a7cdaecce37d83bea9060a1b8be81daba02c00c/releases/4.2.2
MODEL=https://huggingface.co/Cactus-Compute/mirage/resolve/76c1e9e53381aca8fc3843c636216c96ff220122
fetch() { # url dest sha256
  if [[ -f $2 ]] && [[ $(shasum -a 256 $2 | cut -d' ' -f1) == $3 ]]; then echo "ok   $2"; return; fi
  curl -fsSL -o "$2.part" "$1"
  [[ $(shasum -a 256 "$2.part" | cut -d' ' -f1) == $3 ]] || { echo "sha256 mismatch for $2" >&2; rm -f "$2.part"; exit 1; }
  mv "$2.part" "$2"; echo "got  $2"
}
fetch $ENGINE/macos-arm64/libcactus.a vendor/libcactus.a 752bbc33ebe4ddf0028d0aaec20f006800c79f90e96248aa888017823f4870d5
fetch $ENGINE/macos-arm64/cactus.h vendor/cactus.h 79d1afac0ae2945590b55253de71a69c4e8ac79bd4e7d5d53bafd4ece36bab1b
fetch $ENGINE/LICENSE vendor/LICENSE cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30
fetch $MODEL/mirage.cact vendor/mirage.cact 4249a0f7515272ff76b9414bec17d7e7daf84b15b66c7fb4f17fce1e66f9f237
