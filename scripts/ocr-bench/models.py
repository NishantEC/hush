"""Model adapters for run.py. Each has .read(PIL.Image) -> [(text, (x,y,w,h) | None)] and optional .info dict.
Imports are lazy so each venv only needs its own model's packages."""
import numpy as np


def make(name, tile=0, **o):
    return REG[name](tile=tile, **o)


def quad_to_box(q):
    xs = [p[0] for p in q]; ys = [p[1] for p in q]
    return (min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys))


# ---------------------------------------------------------------- tiling for small VLMs
def _cuts(proj, size, lo_frac=0.6):
    """Cut positions about `size` apart, each snapped to the quietest spot (blank row/col) in the window before it."""
    n = len(proj); cuts = [0]
    while n - cuts[-1] > size * 1.35:
        a = cuts[-1] + int(size * lo_frac); b = cuts[-1] + int(size * 1.25)
        w = proj[a:b]
        # last of the quietest positions, so tiles are as full as possible
        cuts.append(a + int(len(w) - 1 - np.argmin(w[::-1])))
    cuts.append(n)
    return cuts


def tiles(im, size):
    """Split into ~size x size tiles, cutting through whitespace where possible. Yields (img, ox, oy)."""
    a = np.asarray(im.convert("L"), dtype=np.float32)
    ink = np.abs(a - np.median(a))  # distance from background
    rows = ink.sum(axis=1); cols = ink.sum(axis=0)
    ys = _cuts(rows, size); xs = _cuts(cols, size)
    for y0, y1 in zip(ys, ys[1:]):
        for x0, x1 in zip(xs, xs[1:]):
            yield im.crop((x0, y0, x1, y1)), x0, y0


# ---------------------------------------------------------------- classic OCR
class Tesseract:
    def __init__(self, tile=0, psm="11", scale="1", **_):
        import pytesseract
        self.t = pytesseract; self.psm = psm; self.scale = int(scale)
        self.info = {"version": str(pytesseract.get_tesseract_version())}

    def read(self, im):
        s = self.scale
        if s != 1:
            im = im.resize((im.width * s, im.height * s))
        d = self.t.image_to_data(im, lang="eng", config=f"--psm {self.psm}", output_type=self.t.Output.DICT)
        groups = {}
        for i, txt in enumerate(d["text"]):
            if not txt.strip() or float(d["conf"][i]) < 0:
                continue
            k = (d["block_num"][i], d["par_num"][i], d["line_num"][i])
            groups.setdefault(k, []).append(i)
        out = []
        for ids in groups.values():
            ids.sort(key=lambda i: d["left"][i])
            x0 = min(d["left"][i] for i in ids); y0 = min(d["top"][i] for i in ids)
            x1 = max(d["left"][i] + d["width"][i] for i in ids); y1 = max(d["top"][i] + d["height"][i] for i in ids)
            # join words with a space only when there is a visible gap
            txt = ""; prev = None
            for i in ids:
                if prev is not None:
                    gap = d["left"][i] - (d["left"][prev] + d["width"][prev])
                    txt += " " if gap > 0.25 * d["height"][i] else ""
                txt += d["text"][i]; prev = i
            out.append((txt, (x0 / s, y0 / s, (x1 - x0) / s, (y1 - y0) / s)))
        return out


class RapidOCR:
    """PP-OCR mobile (det + cls + rec) on onnxruntime. opt ver=v4|v5."""
    def __init__(self, tile=0, ver="v5", scale="1", **_):
        from rapidocr import RapidOCR as R, OCRVersion, EngineType, ModelType, LangDet, LangRec
        v = {"v4": OCRVersion.PPOCRV4, "v5": OCRVersion.PPOCRV5}[ver]
        self.eng = R(params={"Det.engine_type": EngineType.ONNXRUNTIME, "Det.ocr_version": v, "Det.model_type": ModelType.MOBILE,
                             "Rec.engine_type": EngineType.ONNXRUNTIME, "Rec.ocr_version": v, "Rec.model_type": ModelType.MOBILE,
                             "Rec.lang_type": LangRec.EN if ver == "v4" else LangRec.CH,
                             "Global.use_cls": False})
        self.scale = int(scale); self.info = {"ver": ver}

    def read(self, im):
        s = self.scale
        if s != 1:
            im = im.resize((im.width * s, im.height * s))
        r = self.eng(np.asarray(im)[:, :, ::-1])  # BGR
        if r.boxes is None:
            return []
        return [(t, tuple(v / s for v in quad_to_box(b))) for b, t in zip(r.boxes, r.txts)]





class Surya:
    def __init__(self, tile=0, **_):
        from surya.foundation import FoundationPredictor
        from surya.recognition import RecognitionPredictor
        from surya.detection import DetectionPredictor
        self.det = DetectionPredictor()
        self.rec = RecognitionPredictor(FoundationPredictor())

    def read(self, im):
        r = self.rec([im], det_predictor=self.det)[0]
        out = []
        for l in r.text_lines:
            x0, y0, x1, y1 = l.bbox
            out.append((l.text, (x0, y0, x1 - x0, y1 - y0)))
        return out


class OnnxTR:
    """docTR on onnxruntime (onnxtr). Word boxes are grouped into lines by docTR's own layout."""
    def __init__(self, tile=0, det="db_mobilenet_v3_large", rec="crnn_mobilenet_v3_small", **_):
        from onnxtr.models import ocr_predictor
        self.p = ocr_predictor(det_arch=det, reco_arch=rec)
        self.info = {"det": det, "rec": rec}

    def read(self, im):
        from onnxtr.io import DocumentFile
        d = self.p([np.asarray(im)])
        H, W = im.height, im.width
        out = []
        for pg in d.pages:
            for b in pg.blocks:
                for ln in b.lines:
                    (x0, y0), (x1, y1) = ln.geometry
                    out.append((" ".join(w.value for w in ln.words), (x0 * W, y0 * H, (x1 - x0) * W, (y1 - y0) * H)))
        return out


def _device():
    import torch
    return "mps" if torch.backends.mps.is_available() else "cpu"


class Florence2:
    """Florence-2-base, <OCR_WITH_REGION>: lines with quads. Native transformers class, no remote code."""
    def __init__(self, tile=512, model_id="florence-community/Florence-2-base", beams="1", **_):
        import torch
        from transformers import AutoProcessor, Florence2ForConditionalGeneration
        self.torch = torch; self.dev = _device(); self.tile = tile or 512; self.beams = int(beams)
        self.proc = AutoProcessor.from_pretrained(model_id)
        self.m = Florence2ForConditionalGeneration.from_pretrained(model_id, torch_dtype=torch.float32).to(self.dev).eval()
        self.info = {"device": self.dev, "id": model_id}

    def read(self, im):
        out = []
        for t, ox, oy in tiles(im, self.tile):
            inp = self.proc(text="<OCR_WITH_REGION>", images=t, return_tensors="pt").to(self.dev)
            with self.torch.no_grad():
                g = self.m.generate(input_ids=inp["input_ids"], pixel_values=inp["pixel_values"], max_new_tokens=768, num_beams=self.beams, do_sample=False)
            txt = self.proc.batch_decode(g, skip_special_tokens=False)[0]
            r = self.proc.post_process_generation(txt, task="<OCR_WITH_REGION>", image_size=(t.width, t.height))["<OCR_WITH_REGION>"]
            for q, lab in zip(r["quad_boxes"], r["labels"]):
                lab = lab.replace("</s>", "").replace("<s>", "").strip()
                if lab:
                    x, y, w, h = quad_to_box([(q[i], q[i + 1]) for i in range(0, 8, 2)])
                    out.append((lab, (x + ox, y + oy, w, h)))
        return out


class HFVLM:
    """Chat-template VLMs that return text only (LFM2-VL, SmolVLM). One generate call per whitespace-cut tile; no boxes."""
    IDS = {"lfm2vl450": "LiquidAI/LFM2-VL-450M", "lfm2vl16": "LiquidAI/LFM2-VL-1.6B", "smolvlm256": "HuggingFaceTB/SmolVLM-256M-Instruct"}
    PROMPT = "Transcribe all text in this image exactly, one line of text per output line. Do not add commentary."

    def __init__(self, tile=512, key="lfm2vl450", dtype="float32", max_new="512", **_):
        import torch
        from transformers import AutoProcessor, AutoModelForImageTextToText
        self.torch = torch; self.dev = _device(); self.tile = tile or 512; self.max_new = int(max_new)
        mid = self.IDS[key]
        self.proc = AutoProcessor.from_pretrained(mid)
        self.m = AutoModelForImageTextToText.from_pretrained(mid, torch_dtype=getattr(torch, dtype)).to(self.dev).eval()
        self.info = {"device": self.dev, "id": mid, "dtype": dtype}

    def read(self, im):
        out = []
        for t, ox, oy in tiles(im, self.tile):
            conv = [{"role": "user", "content": [{"type": "image", "image": t}, {"type": "text", "text": self.PROMPT}]}]
            inp = self.proc.apply_chat_template(conv, add_generation_prompt=True, return_tensors="pt", return_dict=True, tokenize=True).to(self.dev)
            with self.torch.no_grad():
                g = self.m.generate(**inp, max_new_tokens=self.max_new, do_sample=False)
            txt = self.proc.batch_decode(g[:, inp["input_ids"].shape[1]:], skip_special_tokens=True)[0]
            out += [(l.strip(), None) for l in txt.splitlines() if l.strip()]
        return out


REG = {"tesseract": Tesseract, "rapidocr": RapidOCR, "surya": Surya, "onnxtr": OnnxTR, "florence2": Florence2, "hfvlm": HFVLM}
