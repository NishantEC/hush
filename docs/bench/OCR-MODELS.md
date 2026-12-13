# Small local OCR models vs Apple Vision and Mirage (PARTIAL, paused 2026-12-13)

Status: paused by the owner mid-run. Only the baselines, Tesseract and RapidOCR (PP-OCR) were measured. Surya, LFM2-VL, Florence-2, Granite-Docling, SmolVLM, docTR, PaddleOCR-VL and Live Text were not run. No recommendation yet, only leads.

## Method (what exists)
- Harness: `scripts/ocr-bench/run.py` + `models.py` write JSONL per screen (lines, boxes if the model has them). 2x PNGs are box-downsampled to point size first, like veil-replay. Adapters for tesseract, rapidocr, surya, onnxtr, florence2 (native transformers class) and hfvlm (LFM2-VL, SmolVLM) are written. Only tesseract and rapidocr have been run; the others are untested code.
- Scorer: `src/bin/ocr-score.rs` (builds; reproduces README numbers: Vision accurate tiled 137/138, 0 false, 24 names; Mirage 1 grid 138/138, 0 false, 21 names). Uses default Kinds, names on (NLTagger), and the replay definitions (item caught at >=80% pixel cover; false blur = hidden non-name box overlapping no planted/ignored rect by 30%; names hidden counted apart). Modes: `vision` (exact veil-replay, Apple Vision re-locates the value), `whole` (same rules, whole line blurred, no Apple; the cross-platform view), `text` (for boxless readers: fuzzy text match, no geometry). Whole vs vision-locate gave identical recall/false counts for Tesseract on the suite, because coverage is judged on planted pixels; they differ in blurred area only.
- `ocr-score dump <dir> <out.jsonl> --reader mirage|vision-accurate` writes the app readers in the same JSONL (one grid, Vision tiled).
- Correction: tests/replay is 26 screens with 138 planted values, not 138 screens.
- Held-out set: seed **9137**, 300 screens from `scripts/replay-gen/make-replay-big.mjs` (`--seed 9137 --count 300 --start 0`), 11,321 planted values (name 2701, id 2251, email 2044, phone 1948, key 1117, card 963, secret 297) and 7,871 decoys. Seed 1 is the scale test's; 9137 was never tuned on. It is much denser than tests/replay (about 38 values and 26 decoys a screen), so false blurs are about 6 a screen for every reader (decoys vs rules, not the reader).

## Results so far
Timing is model-only ms per screen (not the whole redact). Load average was 8 to 20 throughout and a scale test was running: all timings are under load. Held-out scored with `--locate whole`.

| Reader | Suite recall | Suite false | Held-out recall | Held-out false/screen | Median / p95 ms (held-out) | Notes |
|---|---|---|---|---|---|---|
| Mirage, 1 grid | 138/138 | 0 | 80.2% | 5.83 | 2447 / 8336 (load 30+) | boxes; ~21 MB |
| Apple Vision accurate, tiled | 137/138 | 0 | 89.8% | 6.12 | 451 / 900 | boxes; Mac only |
| Tesseract 5.5.5, psm 11 | 138/138 | 14 (0.54/screen) | 87.2% | 6.61 | 490 / 1173 | boxes per line; psm 3: 136/138, 4 false; psm 11 at 2x scale: 136/138, 0 false but 2.4x slower |
| RapidOCR PP-OCRv5 mobile (onnxruntime) | 138/138 | 0 | **90.5%** | 7.38 | 923 / 2712 (load 9 to 37) | boxes; det 4.6 MB + rec 15.9 MB; peak RSS 3.1 GB (Python + onnxruntime), cold start 16 s |
| RapidOCR PP-OCRv4 mobile | 137/138 | 0 | not run | not run | suite 950 / 6712 | missed `078-05-1120` read as `SSN078-05-1120`... (labelled-ID line) |

Held-out per kind (whole mode), caught/planted. PP-OCRv5 (2026-12-13, run after the pause): card 950, email 1969, id 2193, key 1088, name 1880, phone 1876, secret 286; non-name 8362/8620 = 97.0% vs Vision 8308/8620 = 96.4%. Its extra false blurs are mostly tracking numbers (UPS 1Z…, AWB, TRK-) read as phone/token, a rules issue shared by every reader. Vision: card 944/963, email 1959/2044, id 2162/2251, key 1078/1117, name 1857/2701, phone 1874/1948, secret 291/297. Tesseract: card 939, email 1909, id 2061, key 1068, name 1730, phone 1908, secret 255. Mirage: card 861, email 1649, id 1871, key 1017, name 1686, phone 1751, secret 246. Names are the weak kind for every reader (names depend on the NLTagger finding them in the line text).

Vision-locate mode (exact veil-replay, held-out): Vision 88.4% / 6.51 false per screen, Mirage 78.8% / 6.21 (median 2447 ms under load 30+).

## Leads
- Tesseract is a surprise: near Vision recall on held-out, 1.6x Vision's median ms on a loaded machine, boxes per line, Apache-2.0, runs on Windows and Linux. Weak spot: false blurs on the suite at psm 11 (14), small-type digits.
- RapidOCR PP-OCRv5 mobile hit 138/138 with 0 false on the suite; the held-out run is the next thing to do (and a PP-OCRv4 miss was a labelled SSN read with the label glued on). ONNX, Apache-2.0 code, PaddleOCR weights Apache-2.0, about 21 MB: the natural cross-platform pack candidate.
- Licenses (from memory, verify before relying): Tesseract Apache-2.0; PP-OCR Apache-2.0; Surya code GPL-3 and weights under a modified AI Pubs Open Rail-M (commercial limits, likely not redistributable in a pack); LFM2-VL LFM Open License (free under a revenue threshold); Florence-2 MIT; SmolVLM and Granite-Docling Apache-2.0; docTR Apache-2.0.
- Boxless readers (LFM2-VL, SmolVLM): value-only blur needs a re-locate step. Options: run Tesseract/PP-OCR detection for boxes and match by text, or blur the whole detected line region.

## Resume
```sh
~/.agents/bin/machine-ok   # only start on OK
cd ~/veil && CARGO_TARGET_DIR=/tmp/ocrbench-target cargo build --release -j 4 --bin ocr-score
node scripts/replay-gen/make-replay-big.mjs --seed 9137 --count 300 --start 0 --out /tmp/ocrbench-data/heldout-9137
uv venv /tmp/ocrbench-venv-classic --python 3.12 && source /tmp/ocrbench-venv-classic/bin/activate
uv pip install pillow numpy pytesseract rapidocr onnxruntime   # + brew install tesseract
python scripts/ocr-bench/run.py --model rapidocr --opt ver=v5 --data /tmp/ocrbench-data/heldout-9137 --out /tmp/o.jsonl
/tmp/ocrbench-target/release/ocr-score /tmp/ocrbench-data/heldout-9137 /tmp/o.jsonl --locate whole --quiet
# baselines
/tmp/ocrbench-target/release/ocr-score dump tests/replay /tmp/v.jsonl --reader vision-accurate
# VLMs: separate venv: uv pip install torch transformers pillow numpy; --model florence2 | hfvlm --opt key=lfm2vl450 --tile 512
# Surya: separate venv, uv pip install surya-ocr
```
Cleanup done: venv, /tmp/ocrbench-*, RapidOCR weights (inside the venv), and the brew tesseract install removed.
