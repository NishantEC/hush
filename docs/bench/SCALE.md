# Replay at scale: Vision vs Mirage (PARTIAL)

Status: **paused by the owner on 2026-12-13.** Phase 1 (generator) is done. Phase 2 has one 500-screen batch for Vision only. Phase 3 got four of six tuning runs. Phase 4 and the documents track were not scored. Everything below is what was measured; nothing is extrapolated.

## What was built

| File | Purpose |
|---|---|
| `scripts/replay-gen/make-replay-big.mjs` | App-screen generator. Seeded: screen `i` of seed `S` depends only on `(S, i)`. Fresh values per screen: Luhn cards (Visa/MC/Amex/Discover), Verhoeff Aadhaar, PAN, SSN, emails, India/US/UK phones, `sk-`/`ghp_`/`AKIA`/`AIza` keys, passwords after labels, names (labelled and bare). 9 templates (chat, email, editor, terminal, sheet, docs, checkout, CRM, patient record), 3 font families, 11-28 px, light/dark/low-contrast/coloured themes, widths 1280-2560, 1x and 2x. Hard negatives: order IDs, dates, times, versions, commit hashes, invoices, rooms, prices, tracking numbers, ticket/build IDs. |
| `scripts/replay-gen/replay-lib.mjs` | Shared value generators. |
| `scripts/replay-gen/make-replay-docs.mjs` | Documents track generator (see below). Smoke-tested on 3 screens per track, **never scored**. |
| `scripts/replay-gen/score-big.mjs` | Aggregates `veil-replay --jsonl` output: recall per kind/sub-kind/size/theme/template/font/scale/width with 95% Wilson intervals, false blurs by decoy kind, ms. |
| `scripts/replay-gen/run-big.sh` | Batches of at most 500: `machine-ok` wait, generate, score, delete images, cool-down. Resumable. |
| `scripts/replay-gen/tune.sh` | Runs named Vision configs one after another on one tuning dir. |

`veil-replay` gained `--jsonl <file>` and `--quiet`. It reads the new truth format (`meta`, `items` with kind/sub/labeled, `decoys`, `ignore`), downsamples 2x screens to point size (the app captures at point size), and attributes each false blur to a decoy kind. A hidden box on a line that holds a planted value and was also flagged as a name counts as a name guess, not a false blur.

Per-value truth records kind, sub-kind, font, size, theme, template and whether the label is on the same line. Images are never committed (`tests/replay-big/` is gitignored). A set is rebuilt from its seed:

```sh
node scripts/replay-gen/make-replay-big.mjs --seed 1 --start 0 --count 500 --out tests/replay-big/1/app-b0
```

The generator acquires and releases the shared Chrome itself (`shared-chrome acquire replay-big`, CDP on 9333, context closed in `finally`).

### Generator fix worth knowing

The first draft planted `MRN 123456`, `Member ID ...` and `DOB ...` without a colon. The detector only knows `MRN:`/`Member ID:`/`DOB:` (as the README says), so those were detector-scope misses, not reading misses. They cost about 4 points of recall. The generator now uses only the documented colon forms. The first Mirage batch (below, "invalid") was run before this fix.

## Seeds

| Seed | Role | Used |
|---|---|---|
| 1 | held-out (Phase 2 and 4) | screens 0-499, Vision only |
| 2 | tuning | screens 0-299 (12,784 values, 9,207 decoys) |

## Results

### Phase 2: seed 1, screens 0-499, vision-accurate tiled 1 grid, language correction off

20,763 planted values, 14,048 decoys. Machine was busy (load 11-17): ms are inflated.

| Metric | Value |
|---|---|
| Recall, all kinds | 17,889/20,763 = 86.2% (85.7-86.6) |
| Recall, without names | 14,822/15,746 = **94.1%** (93.8-94.5) |
| False blurs | 3,038 = 6.08/screen |
| Other names hidden | 2.50/screen |
| ms/screen | median 1,031, p95 2,922 |

| Kind | Recall (95% CI) |
|---|---|
| card | 97.5% (96.7-98.2) |
| email | 95.5% (94.8-96.2) |
| phone | 95.4% (94.6-96.0) |
| secret | 95.7% (93.6-97.1) |
| key | 94.7% (93.6-95.5) |
| id | 90.2% (89.3-91.0) |
| name | 61.1% (59.8-62.5) |

Weak spots inside `id`: PAN 78.6%, Aadhaar 91.5%, MRN 90.8%, SSN 93.4%, DOB 92.6%.
By template: CRM 88.0%, docs 88.7%, patient 92.2%; terminal, email, editor 97-98%.

False blurs (3,038): 1,429 are lines that are not decoys, almost all field labels (`Card`, `Email`, `Phone`) that the pipeline hides as "next to private info" in the CRM and patient grids; 1,234 are tracking numbers (`1Z...`, 12-digit, `AWB ...`); the rest are dates (115), order IDs (85), prices (72), invoices (52). 11% of decoys were hidden overall. These come from the shared detector/pipeline, not from the reader.

**Mirage was not scored with the fixed generator.** An earlier Mirage run on the same 500 screens (with the colon-less labels, so not comparable to the numbers above) gave 80.8% recall without names and 6.05 false blurs/screen at a median of 1,995 ms; Vision on that same set scored 89.3%. Per kind Mirage was lower on email (82.5%), card (86.2%), secret (77.6%) and PAN (57.7%). Treat as indicative only.

Not run: Mirage 1 grid on the fixed set, 2k, 5k, 10k for either reader.

### Where Vision loses (tuning set, seed 2, 300 screens, baseline = 432 missed non-name values)

1. **Values cut by a tile edge.** The default overlap is 8% of a ~600 px tile (about 48 px), narrower than a 10-character value. Examples: `PBHCV2689E` read as `PBHCV2`, `115-23-3542` read as `115-23-:`. Both neighbouring tiles see only part of the value.
2. **Duplicate fragments from overlapping tiles.** `dedupe` keeps both cuts of one line and `stitch` glues them: `Invoice Invoice #567933 37933`.
3. **Values wrapped onto a second row.** 295 values wrapped; 147 (50%) were missed, against 3% for single-row values. Wrapped values are 34% of all misses.
4. **O/0 and I/1 swaps in PANs** (`ERALP9613O` read as `ERALP96130`), and `@` read as `d` or `®`.
5. Names: Apple's tagger finds about 61% of planted names and hides about 2.5 other words per screen.

### Phase 3: tuning on seed 2 (300 screens), non-name recall

| Run | Change | Recall w/o names | False blurs/screen | Median ms |
|---|---|---|---|---|
| A | baseline binary | 9,313/9,745 = 95.6% | 8.17 | 1,099 |
| B | + PAN look-alike fix, `®` as `@` (in `pii.rs`) | 95.9% | 8.20 | 982 |
| C | B + `--merge` (merge sideways-overlapping tile reads), overlap 8% | 97.1% | 7.86 | 951 |
| D | B + `--merge`, overlap 20% | **97.3%** (9,486/9,745) | 8.13 | 1,067 |
| E, F | overlap 30%; overlap 20% without merge | not run | | |
| join, upscale 2x, language pin, revision, minimumTextHeight | not run at scale | | | |

D by kind (A in brackets): id 97.7% (93.3), email 96.1% (95.6), card 98.8% (97.5), key 97.0% (96.0), phone 97.6% (96.9), secret 97.6% (97.6), names 63.3% (62.3). Wrapped values still miss 144/295: merge does not help them. `--join` (below) was written but not scored at scale.

Caveat: C and D were tuned and measured on seed 2 only. They were **not** re-measured on the held-out seed 1, so they are candidates, not confirmed improvements. The false-blur change (7.86 to 8.13) is within noise of the shared pipeline's label and tracking-number blurs.

### Small suite (tests/replay, 26 screens, 138 values), before and after the code in this commit

| Config | Recall | False blurs |
|---|---|---|
| Mirage 1 grid | 138/138 | 0 |
| Vision tiled 1 grid, default flags | 137/138 | 0 |
| Vision tiled, `--merge --overlap 0.2 --join` | 136/138 | 2 |

Default behaviour is unchanged except the PAN and `®` fixes in `pii.rs`; the new reader options are opt-in flags, so the app path is not affected. The `--merge/--overlap/--join` combination lost two values on the small suite, which is one more reason to confirm on seed 1 before turning it on.

## Code in this commit

- `src/pii.rs`: `pan_lookalike` (10-char token that is a PAN after fixing at most two look-alike chars by position; a word would need two real digits), `®` accepted as `@` in the email pattern. Tests added.
- `src/tiles.rs`: `merge_overlaps` (fold contained duplicates, glue partial overlaps without repeating text) and `join_wrapped` (joins two stacked lines when a private value runs across the seam). Unit tests added.
- `src/frame.rs`: `Frame::downsample`, `Frame::upscale`.
- `src/mac/vision_reader.rs`: options `upscale`, `overlap`, `merge`, `join`, `languages`, `revision` (all default off or default value).
- `src/bin/veil-replay.rs`: flags `--merge --overlap <f> --join --upscale <n> --lang <l> --revision <n> --jsonl <f> --quiet`.
- `cargo test -j 4`: 69 passed, 1 ignored.

## Documents track (generator only, not scored)

`make-replay-docs.mjs --track pdf|scan|photo|hand|inapp`, fully fake data and generic layouts (lab report, bank statement, invoice, payslip, discharge summary, filled form):

- `pdf`: page in a Preview-, Drive- or browser-style viewer, zoom 50-150%.
- `scan`: same pages with grey uneven paper, noise, blur, low contrast, JPEG artefacts at quality 25-80, rotation of +/-3 degrees.
- `photo`: perspective warp up to 20 degrees, lighting gradient, shadow band, vignette, motion blur, page partly out of frame; shown in a Photos or chat-attachment frame.
- `hand`: **proxy only.** macOS script fonts (Bradley Hand, Noteworthy, Marker Felt, Chalkboard SE, Apple Chancery, Chalkduster) with varied size, slant and ink. This says nothing reliable about real handwriting, which needs real samples. No real photos were provided in `~/veil/tests/`, so there is no "real samples" row.
- `inapp`: a scaled-down document image pasted into a chat or email thread.

Truth rects are mapped through the real transform (homography from four corner markers), cut into short pieces so rotated lines are not boxed by a big diagonal rectangle. Values only partly in view go to an `ignore` list and are neither scored nor counted as false blurs. Checked by drawing the truth boxes over the images for photo, scan, pdf, hand and inapp. Priority order if resumed: pdf, scan, photo, hand, inapp.

## Resume

```sh
cd ~/veil && cargo build --release --bins
B0=tests/replay-big/bin/veil-replay-base           # copy of the pre-change binary: cp target/release/veil-replay $B0 on a checkout before this commit
# Phase 2: held-out app screens, both readers, batches of 500 with machine-ok waits
scripts/replay-gen/run-big.sh 1 2000 vision mirage        # then START=2000 ... 3000 for 5k, START=5000 ... 5000 for 10k
node scripts/replay-gen/score-big.mjs tests/replay-big/results/1-app-vision.jsonl tests/replay-big/results/1-app-mirage.jsonl   # score one reader at a time
# Phase 3: finish the tuning sweep on seed 2, then confirm the winner on seed 1
node scripts/replay-gen/make-replay-big.mjs --seed 2 --count 300 --out tests/replay-big/2/tune
N=./target/release/veil-replay
scripts/replay-gen/tune.sh tests/replay-big/2/tune /tmp/tune/t "D=$N:--merge --overlap 0.2" "E=$N:--merge --overlap 0.3" "J=$N:--merge --overlap 0.2 --join" "U=$N:--merge --overlap 0.2 --upscale 2"
# Phase 4: final Vision flags on 10,000 held-out screens, e.g.
scripts/replay-gen/run-big.sh 1 10000 "vision:--merge --overlap 0.2" mirage
# Documents track, ~1,000 per track
for t in pdf scan photo hand inapp; do TRACK=$t GENSCRIPT=scripts/replay-gen/make-replay-docs.mjs GENARGS="--track $t" scripts/replay-gen/run-big.sh 1 1000 vision mirage; done
```

Mirage needs `vendor/mirage.cact` (`scripts/fetch-engine.sh`). The runner waits while `machine-ok` says WAIT and runs one process at a time.

## Recommendation so far

Vision-accurate tiled reads the small suite at 99.3% and, on 500 harder generated screens, 94.1% of non-name values with the baseline config; the tuning candidates reach 97.3% on the tuning seed. That is promising but not proven: no Mirage run on the fixed generator, no 2k/5k/10k, no confirmation on a held-out seed, and the documents track is unmeasured. The biggest remaining Vision gap is values wrapped onto a second row (50% missed). Do not call Vision the default until seed 1 confirms the overlap and merge change.
