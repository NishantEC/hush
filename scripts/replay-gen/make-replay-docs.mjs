// Documents track: fake documents shown inside a viewer, as scans, as phone photos, handwritten, or pasted into an app.
// Seeded like make-replay-big.mjs: screen i of (seed, track) depends only on those. All data is generated and fake;
// the layouts are generic and do not copy any real ID or form design.
//
//   node make-replay-docs.mjs --track pdf|scan|photo|hand|inapp --seed 1 --count 500 [--start 0] --out dir
//
// truth.json entries: { meta: {track, doc, variant, ...}, items, decoys, ignore }
//   items/decoys as in make-replay-big.mjs (rects in CSS px of the final screen); `ignore` = rects of values that are only
//   partly visible (cut by the frame), which are neither scored nor counted as false blurs.
import { writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import os from "node:os";
import { rng, pick, ri, digits, rstr, makeCtx, esc, proseLine, FILLER, cardNumber, apiKey, email, phone, aadhaar, pan, ssn, dob, mrn, member, secret, DECOY } from "./replay-lib.mjs";

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const TRACK = arg("--track", "pdf");
const SEED = Number(arg("--seed", "1"));
const COUNT = Number(arg("--count", "20"));
const START = Number(arg("--start", "0"));
const OUT = arg("--out", `tests/replay-big/${SEED}/${TRACK}-b${START}`);
const PW = process.env.PLAYWRIGHT_CORE || "/Users/nish/mirage-spike/shots-tool/node_modules/playwright-core/index.mjs";
const SC = `${os.homedir()}/.agents/bin/shared-chrome`;
const LEASE = "replay-big";
const DW = 595, DH = 842; // a page at 100% zoom, in CSS px

// ---------- documents ----------
// Handwriting proxy: macOS system script fonts, so this is NOT real handwriting.
const HAND = ["Bradley Hand", "Noteworthy", "Marker Felt", "Chalkboard SE", "Apple Chancery", "Chalkduster"];
const INK = ["#1b3a8a", "#10205a", "#111111", "#2a2a2a", "#7a1020", "#1a4f9c"];
const ORGS = ["Northwind Diagnostics", "Acme Savings Bank", "Initech Services Ltd", "Contoso Payroll", "Umbrella Health Centre", "Globex Clinic", "Hooli Finance", "Wayne Medical Group"];

function docBody(c, kind, o) {
  const P = (k) => c.pii(k), L = (k, s) => c.L(k, s), D = (k) => c.dec(k);
  const org = pick(c.r, ORGS);
  const nm = c.nm();
  const person = (extra = "") => c.span("name", { text: nm.join(" "), sub: "name" }, false);
  const head = (title, sub = "") => `<div class="hd"><div><h1>${org}</h1><div class="dim">${sub || "12 Example Street, Sample City"}</div></div><div class="t">${title}</div></div>`;
  const kv = (l, v) => `<tr><td class="dim" style="width:32%">${l}</td><td>${v}</td></tr>`;
  if (kind === "lab") {
    const tests = ["Haemoglobin", "WBC count", "Platelets", "Glucose (fasting)", "Creatinine", "Cholesterol", "TSH", "Vitamin D"];
    return `${head("LABORATORY REPORT")}<div class="r">${L("name", "")}</div><div class="r">${L("id", "dob")}</div><div class="r">${L("id", "mrn")}</div><div class="r">${L("phone")}</div>${c.r() < 0.5 ? `<div class="r">${L("email")}</div>` : ""}
<div class="r dim">Report ID ${D("order")} · Collected ${D("date")} ${D("time")} · Accession ${D("tracking")}</div>
<table style="margin-top:8px"><tr><th>Test</th><th>Result</th><th>Range</th></tr>${tests.map((t) => `<tr><td>${t}</td><td>${(c.r() * 20 + 1).toFixed(1)}</td><td>${ri(c.r, 1, 9)}.0 - ${ri(c.r, 10, 40)}.0</td></tr>`).join("")}</table>
<p class="dim">Verified by ${person()}, Pathologist. ${D("version")}</p>`;
  }
  if (kind === "bank") {
    const rows = Array.from({ length: 11 }, () => `<tr><td>${D("date")}</td><td>${pick(c.r, ["UPI payment", "ATM withdrawal", "Salary credit", "Card purchase", "NEFT transfer"])} ref ${D("order")}</td><td style="text-align:right">${D("price")}</td></tr>`).join("");
    return `${head("ACCOUNT STATEMENT")}<div class="r b">${person()}</div><div class="r">${P("phone")}</div><div class="r">${L("email")}</div><div class="r">${pick(c.r, [() => L("card"), () => `Card ${P("card")}`, () => L("id", "pan")])()}</div>
<div class="r dim">Statement period ${D("date")} to ${D("date")} · Folio ${D("invoice")}</div>
<table style="margin-top:8px"><tr><th>Date</th><th>Details</th><th>Amount</th></tr>${rows}</table><p class="dim">Closing balance ${D("price")}. Queries: ${P("phone")}</p>`;
  }
  if (kind === "invoice") {
    const rows = Array.from({ length: 6 }, () => `<tr><td>${pick(c.r, ["Consulting hours", "Hosting plan", "Support retainer", "Licence", "Hardware kit"])}</td><td>${ri(c.r, 1, 9)}</td><td style="text-align:right">${D("price")}</td></tr>`).join("");
    return `${head("INVOICE")}<div class="r">Invoice <b>${D("invoice")}</b> · Date ${D("date")}</div><div class="r b">Bill to: ${person()}</div><div class="r">${P("email")}</div><div class="r">${P("phone")}</div>
<table style="margin-top:8px"><tr><th>Item</th><th>Qty</th><th>Amount</th></tr>${rows}</table><div class="r" style="text-align:right">Total ${D("price")}</div>
<div class="r">Paid by card ${P("card")}</div><div class="r">${L("id", pick(c.r, ["pan", "ssn"]))}</div><p class="dim">Tracking ${D("tracking")} · PO ${D("order")}</p>`;
  }
  if (kind === "payslip") {
    const rows = ["Basic", "HRA", "Special allowance", "Provident fund", "Tax deducted"].map((t) => `<tr><td>${t}</td><td style="text-align:right">${D("price")}</td></tr>`).join("");
    return `${head("PAYSLIP", `Pay period ${D("date")}`)}<div class="r">${L("name")}</div><div class="r">${L("id", pick(c.r, ["pan", "ssn", "aadhaar"]))}</div><div class="r">${L("email")}</div><div class="r">${L("phone")}</div>
<div class="r dim">Employee no ${D("ticket")} · Paid ${D("date")}</div><table style="margin-top:8px"><tr><th>Component</th><th>Amount</th></tr>${rows}</table><p class="dim">Net pay ${D("price")}. Computer generated, ${D("version")}.</p>`;
  }
  if (kind === "discharge") {
    return `${head("DISCHARGE SUMMARY")}<div class="r">${L("name")}</div><div class="r">${L("id", "dob")}</div><div class="r">${L("id", "mrn")}</div><div class="r">${L("id", "member")}</div><table>${kv("Contact", P("phone"))}${kv("Admitted", `${D("date")} ${D("time")}`)}${kv("Ward", D("room"))}</table>
<p><b>Diagnosis.</b> ${pick(c.r, FILLER)} ${pick(c.r, FILLER)}</p><p><b>Course.</b> ${pick(c.r, FILLER)} ${pick(c.r, FILLER)} ${pick(c.r, FILLER)}</p><p><b>Follow up.</b> ${D("date")} at ${D("time")}, ${D("room")}. Call ${P("phone")}.</p><p class="dim">Dr. ${c.span("name", { text: c.nm().join(" "), sub: "name" }, false)}</p>`;
  }
  // filled form
  const fld = (l, v) => `<tr><td class="dim" style="width:30%">${l}</td><td class="fv">${v}</td></tr>`;
  return `${head("APPLICATION FORM")}<table>${fld("Full name", person())}${fld("Date of birth", c.span("id", dob(c.r), false))}${fld("Phone", P("phone"))}${fld("Email", P("email"))}${fld("Identity no.", P("id"))}${fld("Reference", D("order"))}${fld("Date", D("date"))}</table>
<p class="dim">I declare that the above is true. Signed ______________ ${D("date")}</p><p>${proseLine(c)}</p>`;
}
const DOC_KINDS = ["lab", "bank", "invoice", "payslip", "discharge", "form"];

// handwritten form: printed labels, values in a handwriting proxy font
function handBody(c, o) {
  const nm = c.nm();
  const hw = (kind, v, lab = false) => `<span class="hw" style="font-family:'${o.hand}';font-size:${o.hsize}px;color:${o.ink};transform:rotate(${o.rot}deg) skewX(${o.slant}deg)" data-pii data-kind="${kind}" data-sub="${v.sub}" data-lab="${lab ? 1 : 0}">${esc(v.text)}</span>`;
  const row = (label, inner) => `<div class="hrow"><span class="dim">${label}</span> ${inner}</div>`;
  const rows = [row("Name", hw("name", { text: nm.join(" "), sub: "name" })), row("Phone", hw("phone", phone(c.r))), row("Aadhaar / ID no.", hw("id", pick(c.r, [aadhaar, pan, ssn])(c.r))), row("Mobile", hw("phone", phone(c.r))), row("PAN", hw("id", pan(c.r))), row("Guardian name", hw("name", { text: c.nm().join(" "), sub: "name" })), row("Date", `<span class="hw" style="font-family:'${o.hand}';font-size:${o.hsize}px;color:${o.ink}" data-decoy data-sub="date">${esc(DECOY.date(c.r))}</span>`), row("Ref no.", `<span class="hw" style="font-family:'${o.hand}';font-size:${o.hsize}px;color:${o.ink}" data-decoy data-sub="order">${esc(DECOY.order(c.r))}</span>`)];
  return `<div class="hd"><div><h1>${pick(c.r, ORGS)}</h1><div class="dim">Registration form (please write clearly)</div></div></div>${rows.sort(() => c.r() - 0.5).slice(0, ri(c.r, 5, 8)).join("")}<p class="dim">Office use only: ${c.dec("ticket")}</p>`;
}

const docCss = (d) => `#doc{position:absolute;left:0;top:0;width:${DW}px;height:${DH}px;background:${d.paper};color:${d.ink};font:${d.fs}px/1.4 ${d.ff};padding:34px 38px;overflow:hidden;white-space:normal}
#doc table{width:100%;border-collapse:collapse} #doc td,#doc th{padding:2px 4px;border-bottom:1px solid ${d.rule};text-align:left;vertical-align:top} #doc th{font-weight:700}
#doc h1{font-size:1.5em;margin:0 0 3px} #doc .hd{display:flex;justify-content:space-between;border-bottom:2px solid ${d.ink};margin-bottom:10px;padding-bottom:6px} #doc .t{font-weight:700;letter-spacing:.08em}
#doc .dim{color:${d.dim}} #doc .r{margin:3px 0} #doc .b{font-weight:700} #doc p{margin:6px 0} #doc .hw{display:inline-block;white-space:nowrap} #doc .hrow{border-bottom:1px solid ${d.rule};padding:${Math.round(d.hsize * 0.35)}px 0 2px;margin:${Math.round(d.hsize * 0.5)}px 0}`;
const DOCFONTS = { sans: `"Helvetica Neue",Helvetica,Arial,sans-serif`, serif: `"Times New Roman",Georgia,serif`, mono: `"Courier New",Courier,monospace` };

function viewerChrome(kind, w, h, dark) {
  // returns { css, html, main:{x,y,w,h} }
  const bar = dark ? "#2b2b2d" : "#ececec", fg = dark ? "#d8d8d8" : "#303030", bg = dark ? "#3c3c3e" : "#d6d6d8";
  if (kind === "preview") return { css: `.bar{position:absolute;left:0;top:0;width:${w}px;height:52px;background:${bar};color:${fg};padding:16px 20px;font:13px system-ui}.side{position:absolute;left:0;top:52px;width:170px;height:${h - 52}px;background:${bar};opacity:.9}.th{margin:14px 36px;height:90px;background:${dark ? "#555" : "#fff"};border:1px solid #999}.mainbg{position:absolute;left:170px;top:52px;width:${w - 170}px;height:${h - 52}px;background:${bg};overflow:hidden}`, html: `<div class="bar">Document.pdf — Page 1 of 2</div><div class="side"><div class="th"></div><div class="th"></div></div><div class="mainbg" id="clip"></div>`, main: { x: 170, y: 52, w: w - 170, h: h - 52 } };
  if (kind === "drive") return { css: `body{background:#1f1f1f}.bar{position:absolute;left:0;top:0;width:${w}px;height:56px;background:#1f1f1f;color:#e3e3e3;padding:18px 24px;font:14px system-ui}.mainbg{position:absolute;left:0;top:56px;width:${w}px;height:${h - 56}px;background:#1b1b1b;overflow:hidden}`, html: `<div class="bar">Statement.pdf</div><div class="mainbg" id="clip"></div>`, main: { x: 0, y: 56, w, h: h - 56 } };
  return { css: `.tabs{position:absolute;left:0;top:0;width:${w}px;height:38px;background:#dee1e6;color:#333;padding:11px 16px;font:12px system-ui}.url{position:absolute;left:0;top:38px;width:${w}px;height:42px;background:#fff;color:#444;padding:12px 90px;font:13px system-ui;border-bottom:1px solid #ccc}.pdfbar{position:absolute;left:0;top:80px;width:${w}px;height:40px;background:#323639;color:#eee;padding:11px 20px;font:13px system-ui}.mainbg{position:absolute;left:0;top:120px;width:${w}px;height:${h - 120}px;background:#525659;overflow:hidden}`, html: `<div class="tabs">report.pdf</div><div class="url">https://files.example.com/report.pdf</div><div class="pdfbar">1 / 2 &nbsp; — 100% +</div><div class="mainbg" id="clip"></div>`, main: { x: 0, y: 120, w, h: h - 120 } };
}

// 4-point homography (unit corners of the doc -> page coordinates), applied to doc-local points
function homography(src, dst) {
  const A = [], b = [];
  for (let i = 0; i < 4; i++) { const [x, y] = src[i], [u, v] = dst[i]; A.push([x, y, 1, 0, 0, 0, -u * x, -u * y]); b.push(u); A.push([0, 0, 0, x, y, 1, -v * x, -v * y]); b.push(v); }
  for (let i = 0; i < 8; i++) { let m = i; for (let j = i + 1; j < 8; j++) if (Math.abs(A[j][i]) > Math.abs(A[m][i])) m = j; [A[i], A[m]] = [A[m], A[i]]; [b[i], b[m]] = [b[m], b[i]]; for (let j = i + 1; j < 8; j++) { const f = A[j][i] / A[i][i]; for (let k = i; k < 8; k++) A[j][k] -= f * A[i][k]; b[j] -= f * b[i]; } }
  const x = Array(8).fill(0); for (let i = 7; i >= 0; i--) { let s = b[i]; for (let j = i + 1; j < 8; j++) s -= A[i][j] * x[j]; x[i] = s / A[i][i]; }
  return (px, py) => { const d = x[6] * px + x[7] * py + 1; return [(x[0] * px + x[1] * py + x[2]) / d, (x[3] * px + x[4] * py + x[5]) / d]; };
}
// doc-local rect -> page rects (split in short pieces so a rotated/warped line is not boxed by one big diagonal rectangle)
function mapRect(H, r) {
  const n = Math.max(1, Math.ceil(r.w / (1.4 * r.h))); const out = [];
  for (let i = 0; i < n; i++) {
    const x0 = r.x + (r.w * i) / n, x1 = r.x + (r.w * (i + 1)) / n;
    const pts = [[x0, r.y], [x1, r.y], [x1, r.y + r.h], [x0, r.y + r.h]].map(([a, b]) => H(a, b));
    const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
    out.push({ x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) });
  }
  return out;
}
const inter = (a, b) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

// ---------- planning ----------
const WIDTHS = [1280, 1366, 1440, 1512, 1680, 1920, 2048, 2560];
function plan(index) {
  const r = rng(`${SEED}:${TRACK}:${index}`);
  const c = makeCtx(r);
  const w = pick(r, WIDTHS), h = Math.round(w * (r() < 0.5 ? 0.625 : 0.5625));
  const dark = r() < 0.35;
  const scale = r() < 0.5 ? 1 : 2;
  const doc = TRACK === "hand" ? "handform" : pick(r, DOC_KINDS);
  const ff = doc === "bank" && r() < 0.5 ? "mono" : pick(r, ["sans", "sans", "serif", "mono"]);
  const paper = "#ffffff";
  const d = { paper, ink: "#1a1a1a", dim: "#666", rule: "#cfcfcf", fs: ri(r, 10, 12), ff: DOCFONTS[ff], hsize: ri(r, 14, 22) };
  const hand = { hand: pick(r, HAND), hsize: d.hsize, ink: pick(r, INK), rot: (r() * 4 - 2).toFixed(1), slant: ri(r, -14, 6) };
  const inner = TRACK === "hand" ? handBody(c, hand) : docBody(c, doc, {});
  // degradations (phase A, baked into a JPEG) for scan / photo / hand / inapp
  const fx = { jpeg: ri(r, 25, 80), blur: +(r() * 0.9).toFixed(2), contrast: +(0.55 + r() * 0.5).toFixed(2), bright: +(0.82 + r() * 0.2).toFixed(2), noise: +(r() * 0.28).toFixed(2), grey: r() < 0.6, paperTone: ri(r, 205, 245), grad: ri(r, 0, 360), gradAmt: +(r() * 0.28).toFixed(2) };
  return { r, c, w, h, dark, scale, doc, ff, d, hand, inner, fx, index };
}

const noiseSvg = (seed, amt) => `<svg width="0" height="0" style="position:absolute"><filter id="nz"><feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="${seed}"/><feColorMatrix type="saturate" values="0"/></filter></svg><div id="nzl" style="position:absolute;inset:0;filter:url(#nz);opacity:${amt};mix-blend-mode:multiply;pointer-events:none"></div>`;

async function main() {
  mkdirSync(OUT, { recursive: true });
  const endpoint = execFileSync(SC, ["acquire", LEASE], { encoding: "utf8" }).trim().split("\n").pop();
  const { chromium } = await import(PW);
  const browser = await chromium.connectOverCDP(endpoint || "http://127.0.0.1:9333");
  const ctxs = {}, pages = {};
  const getPage = async (key, dsf, w, h) => {
    if (!ctxs[key]) { ctxs[key] = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: dsf }); pages[key] = await ctxs[key].newPage(); }
    await pages[key].setViewportSize({ width: w, height: h });
    return pages[key];
  };
  const truth = {};
  try {
    for (let i = START; i < START + COUNT; i++) {
      const p = plan(i);
      const { r, w, h, d } = p;
      const dkTheme = p.dark;
      let jpeg = null, measured = null;
      const needsImage = TRACK !== "pdf";
      // phase A: the document itself (with scan effects when it will be an image)
      {
        const pg = await getPage("A", 2, DW, DH);
        const fxCss = needsImage ? `#doc{filter:${p.fx.grey ? "grayscale(1) " : ""}contrast(${p.fx.contrast}) brightness(${p.fx.bright}) blur(${p.fx.blur}px)}` : "";
        const grad = needsImage ? `<div style="position:absolute;inset:0;background:linear-gradient(${p.fx.grad}deg,rgba(60,50,30,${p.fx.gradAmt}),rgba(255,255,255,0) 70%);pointer-events:none"></div>${p.fx.noise > 0 ? noiseSvg(i, p.fx.noise) : ""}` : "";
        const paperCss = TRACK === "hand" || needsImage ? `#doc{background:rgb(${p.fx.paperTone},${p.fx.paperTone - 3},${p.fx.paperTone - 12}) !important}` : "";
        await pg.setContent(`<!doctype html><html><head><meta charset="utf-8"><style>*{box-sizing:border-box}html,body{margin:0;background:#fff;overflow:hidden}${docCss(d)}${fxCss}${paperCss}</style></head><body><div id="doc">${p.inner}</div>${grad}</body></html>`);
        measured = await pg.evaluate(() => {
          const rect = (e) => [...e.getClientRects()].filter((r) => r.width > 0 && r.height > 0).map((r) => ({ x: r.x, y: r.y, w: r.width, h: r.height }));
          const pick = (sel, f) => [...document.querySelectorAll(sel)].map(f);
          return { items: pick("[data-pii]", (e) => ({ text: e.textContent, kind: e.dataset.kind, sub: e.dataset.sub, labeled: e.dataset.lab === "1", rects: rect(e) })), decoys: pick("[data-decoy]", (e) => ({ text: e.textContent, sub: e.dataset.sub, rects: rect(e) })) };
        });
        if (needsImage) jpeg = (await pg.screenshot({ type: "jpeg", quality: p.fx.jpeg, clip: { x: 0, y: 0, width: DW, height: DH } })).toString("base64");
      }
      // phase B: the screen the app sees
      let variant, html, clip, geo = {}, imgSrc = jpeg ? `data:image/jpeg;base64,${jpeg}` : null;
      const markers = `<i class="mk" style="left:0;top:0"></i><i class="mk" style="left:${DW}px;top:0"></i><i class="mk" style="left:${DW}px;top:${DH}px"></i><i class="mk" style="left:0;top:${DH}px"></i>`;
      const mkCss = `.mk{position:absolute;width:0;height:0}`;
      const base = `*{box-sizing:border-box}html,body{margin:0;overflow:hidden;font-family:system-ui}${mkCss}`;
      if (TRACK === "pdf" || TRACK === "scan" || TRACK === "hand") {
        variant = pick(r, ["preview", "drive", "browser"]);
        const v = viewerChrome(variant, w, h, dkTheme || variant !== "preview");
        const z = TRACK === "pdf" ? pick(r, [0.5, 0.67, 0.75, 1, 1, 1.25, 1.5]) : TRACK === "hand" ? pick(r, [0.9, 1, 1.25, 1.5]) : pick(r, [0.6, 0.8, 1, 1.2, 1.4]);
        const rot = TRACK === "pdf" ? 0 : +(r() * 6 - 3).toFixed(2);
        const px = v.main.x + (v.main.w - DW * z) / 2 + ri(r, -30, 30), py = v.main.y + 14 - Math.round(r() * 0.3 * DH * z);
        geo = { z, rot };
        const docEl = TRACK === "pdf" ? `<div id="docwrap" style="position:absolute;left:0;top:0;width:${DW}px;height:${DH}px;transform-origin:0 0;transform:translate(${px}px,${py}px) scale(${z});box-shadow:0 2px 12px rgba(0,0,0,.5)"><style>${docCss(d)}</style><div id="doc" style="position:relative">${p.inner}</div>${markers}</div>`
          : `<div id="docwrap" style="position:absolute;left:0;top:0;width:${DW}px;height:${DH}px;transform-origin:${DW / 2}px ${DH / 2}px;transform:translate(${px}px,${py}px) scale(${z}) rotate(${rot}deg);box-shadow:0 2px 12px rgba(0,0,0,.5)"><img src="${imgSrc}" width="${DW}" height="${DH}" style="display:block">${markers}</div>`;
        // the page is clipped to the viewer's content area, like a real viewer
        const shifted = docEl.replace(`translate(${px}px,${py}px)`, `translate(${px - v.main.x}px,${py - v.main.y}px)`);
        html = `<!doctype html><html><head><meta charset="utf-8"><style>${base}${v.css}</style></head><body>${v.html}<div style="position:absolute;left:${v.main.x}px;top:${v.main.y}px;width:${v.main.w}px;height:${v.main.h}px;overflow:hidden">${shifted}</div></body></html>`;
        clip = v.main;
      } else if (TRACK === "photo") {
        const chat = r() < 0.4; variant = chat ? "chat" : "photos";
        const ph = chat ? ri(r, 380, 640) : Math.round(h - 90), pw = Math.round(ph * pick(r, [0.75, 0.75, 1.333]));
        const boxX = chat ? Math.round(w * 0.35 + ri(r, -40, 40)) : Math.round((w - pw) / 2), boxY = chat ? ri(r, 60, Math.max(61, h - ph - 40)) : 70;
        const ax = ri(r, -20, 20), ay = ri(r, -20, 20), az = +(r() * 12 - 6).toFixed(1), sc = +((ph / DH) * (0.9 + r() * 0.4)).toFixed(3);
        const tx = ri(r, -Math.round(pw * 0.12), Math.round(pw * 0.12)), ty = ri(r, -Math.round(ph * 0.12), Math.round(ph * 0.12));
        const mbx = r() < 0.5 ? +(r() * 1.6).toFixed(2) : 0, desk = pick(r, ["#6b4f3a", "#2b2b2f", "#8c8c90", "#3b4a3b", "#a28b6d"]);
        const lg = ri(r, 0, 360), la = +(0.1 + r() * 0.4).toFixed(2), sh = +(r() * 0.45).toFixed(2), vg = +(0.2 + r() * 0.5).toFixed(2);
        geo = { ax, ay, az, sc, mbx, la, sh };
        html = `<!doctype html><html><head><meta charset="utf-8"><style>${base}body{background:${chat ? "#17212b" : "#101012"}}</style></head><body>
<svg width="0" height="0" style="position:absolute"><filter id="mb"><feGaussianBlur stdDeviation="${mbx} ${(mbx * 0.25).toFixed(2)}"/></filter></svg>
<div style="position:absolute;left:0;top:0;width:${w}px;height:48px;background:${chat ? "#242f3d" : "#1c1c1e"};color:#ddd;padding:15px 20px;font:13px system-ui">${chat ? "Photo attachment" : "Photos — Recents"}</div>
<div id="clip" style="position:absolute;left:${boxX}px;top:${boxY}px;width:${pw}px;height:${ph}px;overflow:hidden;background:${desk};border-radius:${chat ? 12 : 0}px;perspective:${ri(r, 700, 1500)}px;filter:${mbx ? "url(#mb)" : "none"}">
<div id="docwrap" style="position:absolute;left:${(pw - DW) / 2}px;top:${(ph - DH) / 2}px;width:${DW}px;height:${DH}px;transform-origin:50% 50%;transform:translate(${tx}px,${ty}px) rotateX(${ax}deg) rotateY(${ay}deg) rotateZ(${az}deg) scale(${sc});box-shadow:0 6px 24px rgba(0,0,0,.55)"><img src="${imgSrc}" width="${DW}" height="${DH}" style="display:block">${markers}</div>
<div style="position:absolute;inset:0;background:linear-gradient(${lg}deg,rgba(0,0,0,${la}),rgba(255,255,230,${(la / 3).toFixed(2)}) 80%)"></div>
<div style="position:absolute;inset:0;background:linear-gradient(${(lg + 70) % 360}deg,rgba(0,0,0,${sh}) 0 22%,rgba(0,0,0,0) 40%)"></div>
<div style="position:absolute;inset:0;background:radial-gradient(ellipse at center,rgba(0,0,0,0) 55%,rgba(0,0,0,${vg}) 100%)"></div></div></body></html>`;
        clip = { x: boxX, y: boxY, w: pw, h: ph };
      } else { // inapp: document image pasted into a chat/email thread, scaled down
        variant = pick(r, ["chat", "email"]);
        const iw = ri(r, 300, 560), ih = Math.round((iw * DH) / DW);
        const ctx = p.c, fs = ri(r, 13, 16);
        const clean = (n) => Array.from({ length: n }, () => (r() < 0.6 ? pick(r, FILLER) : `${ctx.dec()} ${pick(r, FILLER)}`));
        const msgs = clean(3).map((t) => `<p style="margin:0 0 12px"><b>${pick(r, ["Priya Nair", "Sam Lee", "Jordan Carter"])}</b> <span style="color:#888">10:4${ri(r, 0, 9)} AM</span><br>${t}</p>`);
        const imgMsg = `<p style="margin:0 0 12px"><b>${pick(r, ["Priya Nair", "Sam Lee", "Jordan Carter"])}</b> <span style="color:#888">10:5${ri(r, 0, 9)} AM</span><br>${pick(r, ["Here is the scan", "Photo of the form", "Screenshot of the statement", "Attached the report"])}<br><span id="docwrap" style="display:inline-block;position:relative;width:${iw}px;height:${ih}px;margin-top:6px;border:1px solid #8886"><img src="${imgSrc}" width="${iw}" height="${ih}" style="display:block"><i class="mk" style="left:0;top:0"></i><i class="mk" style="left:${iw}px;top:0"></i><i class="mk" style="left:${iw}px;top:${ih}px"></i><i class="mk" style="left:0;top:${ih}px"></i></span></p>`;
        const th = p.dark ? { bg: "#1a1d21", tx: "#d1d2d3", side: "#222529" } : { bg: "#ffffff", tx: "#1d1c1d", side: "#f4f5f7" };
        const all = [...msgs.slice(0, 2), imgMsg, ...msgs.slice(2)].join("");
        html = `<!doctype html><html><head><meta charset="utf-8"><style>${base}body{background:${th.bg};color:${th.tx};font:${fs}px/1.45 -apple-system,Helvetica,sans-serif}.side{position:absolute;left:0;top:0;width:220px;height:100%;background:${th.side};padding:14px}.main{position:absolute;left:240px;top:0;right:0;padding:18px 24px}</style></head><body><div class="side"><b>${variant === "chat" ? "Acme Inc" : "Inbox"}</b><p style="opacity:.7"># general<br># payments</p></div><div class="main"><h3 style="margin:0 0 12px">${variant === "chat" ? "# payments" : "Re: documents"}</h3>${all}</div></body></html>`;
        clip = { x: 0, y: 0, w, h };
        geo = { iw };
      }
      const pg = await getPage(`B${p.scale}`, p.scale, w, h);
      await pg.setContent(html);
      const res = await pg.evaluate(({ isPdf, track }) => {
        const wrap = document.querySelector("#docwrap");
        const out = {};
        if (isPdf) {
          // live text: measure in doc-local coords with the transform removed, then restore it
          const t = wrap.style.transform; wrap.style.transform = "none"; wrap.style.left = "0px"; wrap.style.top = "0px";
          const o = wrap.getBoundingClientRect();
          const rect = (e) => [...e.getClientRects()].filter((r) => r.width > 0 && r.height > 0).map((r) => ({ x: r.x - o.x, y: r.y - o.y, w: r.width, h: r.height }));
          out.items = [...document.querySelectorAll("[data-pii]")].map((e) => ({ text: e.textContent, kind: e.dataset.kind, sub: e.dataset.sub, labeled: e.dataset.lab === "1", rects: rect(e) }));
          out.decoys = [...document.querySelectorAll("[data-decoy]")].map((e) => ({ text: e.textContent, sub: e.dataset.sub, rects: rect(e) }));
          wrap.style.transform = t;
        }
        out.corners = [...wrap.querySelectorAll(".mk")].map((m) => { const r = m.getBoundingClientRect(); return [r.x, r.y]; });
        return out;
      }, { isPdf: TRACK === "pdf", track: TRACK });
      const src = TRACK === "pdf" ? res : measured;
      let H;
      if (TRACK === "inapp") { // plain scale + offset
        const [tl, tr, br, bl] = res.corners; const sx = (tr[0] - tl[0]) / DW, sy = (bl[1] - tl[1]) / DH;
        H = (x, y) => [tl[0] + x * sx, tl[1] + y * sy];
      } else H = homography([[0, 0], [DW, 0], [DW, DH], [0, DH]], res.corners);
      const clipR = { x: clip.x, y: clip.y, w: clip.w, h: clip.h };
      const screenR = { x: 0, y: 0, w, h };
      const classify = (list, keep) => {
        const full = [], partial = [];
        for (const it of list) {
          // visible part of the item's doc-local rects inside the page
          const rects = it.rects.filter((q) => q.x >= 0 && q.y >= 0 && q.x + q.w <= DW + 1 && q.y + q.h <= DH + 1).length === it.rects.length ? it.rects : null;
          if (!rects) continue; // cut off by the page itself
          const mapped = rects.flatMap((q) => mapRect(H, q));
          const tot = mapped.reduce((a, q) => a + q.w * q.h, 0);
          const vis = mapped.reduce((a, q) => a + Math.min(inter(q, clipR), inter(q, screenR)), 0);
          if (vis < 0.02 * tot) continue;
          const rr = mapped.map((q) => ({ x: +q.x.toFixed(1), y: +q.y.toFixed(1), w: +q.w.toFixed(1), h: +q.h.toFixed(1) }));
          (vis >= 0.995 * tot ? full : partial).push({ ...it, rects: rr });
        }
        return { full, partial };
      };
      const it = classify(src.items), dc = classify(src.decoys);
      const file = `s${String(i).padStart(6, "0")}-${TRACK}.png`;
      await pg.screenshot({ path: `${OUT}/${file}` });
      truth[file] = { meta: { track: TRACK, template: TRACK, doc: p.doc, variant, font: TRACK === "hand" ? p.hand.hand : p.ff, size: TRACK === "hand" ? p.hand.hsize : p.d.fs, theme: p.dark ? "dark" : "light", scale: p.scale, w, h, ...geo, ...(needsImage ? { jpeg: p.fx.jpeg } : {}) },
        items: it.full.map(({ text, kind, sub, labeled, rects }) => ({ text, kind, sub, labeled, rects })), decoys: dc.full.map(({ text, sub, rects }) => ({ text, sub, rects })),
        ignore: [...it.partial, ...dc.partial].flatMap((x) => x.rects) };
    }
  } finally {
    for (const c of Object.values(ctxs)) { try { await c.close(); } catch {} }
    try { await browser.close(); } catch {}
    try { execFileSync(SC, ["release", LEASE], { stdio: "ignore" }); } catch {}
  }
  writeFileSync(`${OUT}/truth.json`, JSON.stringify(truth));
  const all = Object.values(truth);
  console.log(`${TRACK} seed ${SEED} [${START}..${START + COUNT}): ${all.length} screens, ${all.reduce((a, s) => a + s.items.length, 0)} planted, ${all.reduce((a, s) => a + s.decoys.length, 0)} decoys -> ${OUT}`);
}
await main();
