#!/usr/bin/env python3
"""Run one OCR model over a replay-style dir (PNGs + truth.json) and write JSONL for `ocr-score`.

  python run.py --model tesseract --data DIR --out out.jsonl [--files list.txt] [--limit N] [--tile 512]

Rows: {"file", "ms", "lines": [{"text", "x","y","w","h"}]}; x/y/w/h are omitted when the model gives no boxes.
Coordinates are in the point-size frame: 2x PNGs are box-downsampled to meta.w x meta.h first (as veil-replay does).
Last row: {"_meta": {...}} with load time, first-screen time, peak RSS, load average, model size.
Run one model per process so peak RSS is that model's own.
"""
import argparse, json, os, resource, sys, time
import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import models  # noqa: E402


def load_frame(path, meta):
    im = Image.open(path).convert("RGB")
    mw, mh = (meta or {}).get("w"), (meta or {}).get("h")
    if mw and mh and im.width > mw and im.width % mw == 0 and im.height == mh * (im.width // mw):
        im = im.reduce(im.width // mw)  # box average, like Frame::downsample
    return im


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--data", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--files")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--stride", type=int, default=1, help="take every Nth screen (spreads a subset over all templates)")
    ap.add_argument("--tile", type=int, default=0, help="VLMs: tile edge in px (0 = model default)")
    ap.add_argument("--opt", default="", help="model-specific options, k=v,k=v")
    a = ap.parse_args()
    opts = dict(kv.split("=", 1) for kv in a.opt.split(",") if kv)
    truth = json.load(open(os.path.join(a.data, "truth.json")))
    files = sorted(truth)
    if a.files:
        keep = set(open(a.files).read().split())
        files = [f for f in files if f in keep]
    files = files[:: a.stride]
    if a.limit:
        files = files[: a.limit]
    la0 = os.getloadavg()
    t0 = time.time()
    m = models.make(a.model, tile=a.tile, **opts)
    load_s = time.time() - t0
    out = open(a.out, "w")
    first_ms = None
    mss = []
    for i, f in enumerate(files):
        entry = truth[f]
        meta = entry.get("meta") if isinstance(entry, dict) else None
        im = load_frame(os.path.join(a.data, f), meta)
        t = time.perf_counter()
        lines = m.read(im)
        ms = (time.perf_counter() - t) * 1000
        if first_ms is None:
            first_ms = ms
        mss.append(ms)
        rows = []
        for ln in lines:
            r = {"text": ln[0]}
            if ln[1] is not None:
                x, y, w, h = ln[1]
                r.update(x=float(x), y=float(y), w=float(w), h=float(h))
            rows.append(r)
        out.write(json.dumps({"file": f, "ms": ms, "lines": rows}) + "\n")
        out.flush()
        print(f"[{i+1}/{len(files)}] {f} {ms:.0f} ms, {len(rows)} lines", file=sys.stderr)
    rss = max(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss, resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss) / 1e6  # bytes on macOS; children = the tesseract subprocess
    meta = {"model": a.model, "opts": opts, "tile": a.tile, "load_s": load_s, "first_ms": first_ms,
            "cold_start_ms": load_s * 1000 + (first_ms or 0), "peak_rss_mb": rss,
            "load_avg_start": la0, "load_avg_end": os.getloadavg(), "screens": len(files), "info": getattr(m, "info", {})}
    out.write(json.dumps({"_meta": meta}) + "\n")
    print(json.dumps(meta), file=sys.stderr)


if __name__ == "__main__":
    main()
