# Screen reader comparison: Mirage vs Apple Vision

Question: can Apple Vision's `VNRecognizeTextRequest` replace Mirage as the main reader, so the app ships with no model download?

## Setup

- Date: 2026-12-13
- Machine: MacBook (Apple M4 Pro, 14 cores, 48 GB), macOS 26.5.1, AC power, thermal nominal.
- Load: busy machine (iOS simulator and a VM running). Load average 6.2 to 10.3 (1 min) at the start of each run, about 8.3 (15 min) throughout. `machine-ok` said OK before every run. Absolute ms are inflated by this load; compare readers to each other, not to other days.
- Replay set: `tests/replay`, 26 screens, 138 planted values. Each config was run twice, alternating through all configs (round 1, then round 2), one process per run. The two runs agreed on recall and false blurs every time; ms are shown as run1 / run2.
- Code: `src/mac/vision_reader.rs` (new, experimental, not used by the app). Mirage stays the default in `veil-replay`.

## Commands

```sh
cargo build --release
B=./target/release/veil-replay
$B tests/replay --reader mirage --fast
$B tests/replay --reader mirage
$B tests/replay --reader vision-fast
$B tests/replay --reader vision-accurate
$B tests/replay --reader vision-accurate --tiles --fast
$B tests/replay --reader vision-accurate --tiles
$B tests/replay --reader vision-accurate --tiles --fast --correction
```

Flags: `--fast` = one tile grid (the app's normal mode); without it, two grids (thorough). For Vision readers, whole-frame is the default; `--tiles` runs Vision per tile of those grids and stitches (same tiling as Mirage). `--correction` turns on `usesLanguageCorrection` (off otherwise). `--min-height <0..1>` sets `minimumTextHeight`.

## Results

| Reader | Recall | False blurs | Names hidden | Median ms/screen | p95 ms | Cold start ms |
|---|---|---|---|---|---|---|
| mirage, 1 grid (`--fast`) | 138/138 (100%) | 0 | 21 | 679 / 583 | 971 / 821 | 528 / 585 |
| mirage, 2 grids (default) | 136/138 (98.6%) | 1 | 23 | 1441 / 1239 | 2137 / 1908 | 1152 / 990 |
| vision-fast, whole frame | 111/138 (80.4%) | 9 | 18 | 120 / 123 | 240 / 232 | 412 / 383 |
| vision-accurate, whole frame | 133/138 (96.4%) | 0 | 24 | 207 / 202 | 306 / 307 | 306 / 307 |
| vision-accurate, tiled 1 grid | 137/138 (99.3%) | 0 | 24 | 307 / 315 | 409 / 473 | 377 / 382 |
| vision-accurate, tiled 2 grids | 138/138 (100%) | 3 | 24 | 509 / 515 | 709 / 674 | 547 / 585 |
| vision-accurate, tiled 1 grid, language correction on | 137/138 (99.3%) | 0 | 24 | 371 / 379 | 529 / 625 | 529 / 690 |

Notes on columns:
- "Names hidden" counts lines hidden only for a name that is not a planted value; it is not a false blur. Vision reads more text, so it finds slightly more names.
- Cold start = reader setup plus the first screen end to end (the first screen includes warm-up). Mirage load itself is only ~16 ms (it reads the file); the cost is in the first inference. Vision has no load step. Per-screen times include the whole `pipeline::redact`, not only OCR.
- p95 over 26 screens is effectively the second-slowest screen.
- Mirage's default (2 grids) is slower and missed 2 values that 1 grid caught. The app's per-frame mode is whichever `thorough` flag is set; `--fast` matches the README.
- The replay pass bar (every planted item covered, under 1 false blur per screen) is met by mirage 1 grid and vision-accurate tiled 2 grids. Vision-accurate tiled 1 grid is one value short.

## What each reader misses

(From `MISS` lines, run 1.)

- **vision-fast** (all 27 misses): garbles digits and symbols badly. Examples: `(415) 555-0137` read as `141515S>0137`, `078-05-1120` as `SSN 07W5-1120`, `priya.nair@finlytics.io` as `lintytKs.io`, passwords as `Tr0ub4dor&3` mangled to `TrOub4th)r&3`, `4821 9034 5512` as `4821 W34 S512`. Also 9 false blurs on JSON keys such as `'phone":` and `'name":`.
- **vision-accurate, whole frame** (5 misses): 3 are small text it returns nothing for (`priya.nair@finlytics.io`, `+91 98450 12345`, `3782 822463 10005`, `ocr=[]`), and 2 are `BNZPM2501F` read as `BZPM2501F` / `BIZM2501F` (dropped or swapped letter). Small text is the issue: Vision downsizes a whole 1512/1920 px frame.
- **vision-accurate, tiled 1 grid** (1 miss): `ghp_7HkQ2mZpL9rT4vB8nW1cY6dE` read as `GIOE=9hp7kQ2m2pl94-B8W L9rT4vB8nW1cY6dE`. A long GitHub token in small type; Vision mangles the prefix.
- **vision-accurate, tiled 2 grids**: no misses; 3 false blurs (`From: HR`, `e coc.`, `me`), all "next to private info" lines, i.e. the extra grid yields duplicate fragments that sit beside a real value.
- **mirage, 2 grids** (2 misses): a long line (`j.carter@northwind-mail.com`, `+1 212 555 0199`) split across tiles with the split fragment dropped (73% covered, under the 80% bar). The one false blur is the word `card` next to a card number.
- **mirage, 1 grid**: no misses and no false blurs on this set.
- **Language correction** (on vs off): no change in recall or false blurs for vision-accurate; ~20% slower. On vision-fast it lowered recall (105 vs 111). Keep it off.
- `--min-height 0.005` on whole-frame accurate changed nothing (133/138).

## Takeaway

Vision-accurate, tiled with the app's single grid, with language correction off, reads 99.3% of planted values with 0 false blurs, in about half Mirage's per-screen time on this loaded machine, with no model download. It is one value (a long GitHub token) short of the pass bar, and the replay set is synthetic: 26 generated screens, 138 values, dark and light variants at two widths. `vision-fast` is not usable. Whole-frame accurate (no tiling) is fastest but misses small text.
