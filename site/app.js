// Veil landing page. No dependencies.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------------ mosaic
// Draw the element's text into a canvas, average it into blocks and show the blocks scaled up:
// the same kind of mosaic Veil draws over a value.
const BLOCK = 7;
const PAD = 3;

function bgOf(el) {
  for (let n = el; n; n = n.parentElement) {
    const c = getComputedStyle(n).backgroundColor;
    if (c && c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
  }
  return "rgb(255, 255, 255)";
}
const rgb = (css) => (css.match(/[\d.]+/g) || [255, 255, 255]).slice(0, 3).map(Number);

function wrap(ctx, text, max) {
  const out = [];
  let cur = "";
  for (let w of text.split(/\s+/)) {
    while (ctx.measureText(w).width > max && w.length > 1) {
      let k = w.length - 1;
      while (k > 1 && ctx.measureText(w.slice(0, k)).width > max) k--;
      if (cur) { out.push(cur); cur = ""; }
      out.push(w.slice(0, k));
      w = w.slice(k);
    }
    const t = cur ? cur + " " + w : w;
    if (ctx.measureText(t).width > max && cur) { out.push(cur); cur = w; } else cur = t;
  }
  if (cur) out.push(cur);
  return out;
}

function mosaic(el) {
  el.querySelector(":scope > canvas.mz")?.remove();
  const rects = el.getClientRects();
  if (!rects.length) return;
  const w = el.offsetWidth, h = el.offsetHeight;
  if (!w || !h) return;
  const cs = getComputedStyle(el);
  const W = w + PAD * 2, H = h + PAD * 2;
  const full = document.createElement("canvas");
  full.width = W; full.height = H;
  const c = full.getContext("2d", { willReadFrequently: true });
  const bg = bgOf(el.parentElement || el);
  c.fillStyle = bg; c.fillRect(0, 0, W, H);
  c.fillStyle = cs.color;
  c.font = `${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
  c.textBaseline = "middle";
  const lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.4;
  const text = el.textContent.trim();
  // one rendered line: draw it as is (wrapping by measure would split "(415) 555-0137" early)
  const lines = el.getClientRects().length > 1 || h > lh * 1.6 ? wrap(c, text, w + 1) : [text.replace(/\s+/g, " ")];
  lines.forEach((t, i) => c.fillText(t, PAD, PAD + lh * (i + 0.5)));
  const cw = Math.ceil(W / BLOCK), ch = Math.ceil(H / BLOCK);
  const src = c.getImageData(0, 0, W, H).data;
  const out = document.createElement("canvas");
  out.width = cw; out.height = ch;
  const o = out.getContext("2d");
  const img = o.createImageData(cw, ch);
  const [br, bgg, bb] = rgb(bg);
  for (let by = 0; by < ch; by++) for (let bx = 0; bx < cw; bx++) {
    let r = 0, g = 0, b = 0, n = 0;
    for (let y = by * BLOCK; y < Math.min(H, (by + 1) * BLOCK); y++) for (let x = bx * BLOCK; x < Math.min(W, (bx + 1) * BLOCK); x++) {
      const i = (y * W + x) * 4; r += src[i]; g += src[i + 1]; b += src[i + 2]; n++;
    }
    const k = 1.9, j = (by * cw + bx) * 4;
    img.data[j] = Math.max(0, Math.min(255, br + (r / n - br) * k));
    img.data[j + 1] = Math.max(0, Math.min(255, bgg + (g / n - bgg) * k));
    img.data[j + 2] = Math.max(0, Math.min(255, bb + (b / n - bb) * k));
    img.data[j + 3] = 255;
  }
  o.putImageData(img, 0, 0);
  out.className = "mz";
  Object.assign(out.style, { left: -PAD + "px", top: -PAD + "px", width: cw * BLOCK + "px", height: ch * BLOCK + "px" });
  el.appendChild(out);
}
const mosaicAll = (root) => $$(".pii", root).forEach(mosaic);

// ------------------------------------------------------------------ hero: hold to see your side
const heroMail = $("#heroMail");
const hold = $("#hold");
const setHeld = (on) => {
  heroMail.classList.toggle("redact", !on);
  hold.setAttribute("aria-pressed", on);
  hold.textContent = on ? "Your screen. Let go to see theirs." : "Hold to see your screen";
};
hold.addEventListener("pointerdown", (e) => { hold.setPointerCapture(e.pointerId); setHeld(true); });
for (const ev of ["pointerup", "pointercancel", "lostpointercapture"]) hold.addEventListener(ev, () => setHeld(false));
hold.addEventListener("keydown", (e) => { if ((e.key === " " || e.key === "Enter") && !e.repeat) { e.preventDefault(); setHeld(true); } });
hold.addEventListener("keyup", (e) => { if (e.key === " " || e.key === "Enter") setHeld(false); });

// a message arrives mid-call; the call sees it already blurred
async function toastLoop() {
  const t = $("#toast");
  if (reduced) { t.classList.add("in"); mosaicAll(t); return; }
  for (;;) {
    await wait(2600);
    t.classList.add("in");
    mosaicAll(t);
    await wait(4200);
    t.classList.remove("in");
    await wait(1800);
  }
}

// ------------------------------------------------------------------ moments: flip to your side
$$(".moment").forEach((m) => {
  const target = $(".redact", m) || $(".win, .note", m);
  const btn = $(".flip", m);
  btn.addEventListener("click", () => {
    const yours = target.classList.contains("redact");
    target.classList.toggle("redact", !yours);
    btn.setAttribute("aria-pressed", yours);
    btn.textContent = yours ? "Show their side" : "Show your side";
  });
});

// ------------------------------------------------------------------ how: sticky chapters
const stage = $("#stage");
const chapters = $$(".chapter");
const tabs = $$(".tabs button");
function go(step) {
  stage.dataset.step = step;
  chapters.forEach((c) => c.classList.toggle("active", +c.dataset.step === step));
  tabs.forEach((t) => t.setAttribute("aria-selected", +t.dataset.go === step));
  if (step === 2) renderEdit();
}
tabs.forEach((t) => t.addEventListener("click", () => {
  const step = +t.dataset.go;
  if (matchMedia("(max-width: 980px)").matches) return go(step);
  chapters[step].scrollIntoView({ behavior: reduced ? "auto" : "smooth", block: "center" });
}));
const chapterIO = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) go(+e.target.dataset.step); }), { rootMargin: "-45% 0px -45% 0px" });
chapters.forEach((c) => chapterIO.observe(c));

// ------------------------------------------------------------------ edit mode demo
// Each line: text, and the private value inside it (null = nothing private found).
const MAIL = [
  { t: "Invoice 2291 is overdue", v: null, subj: true },
  { t: "From: Billing <accounts@acme-payroll.co>", v: "<accounts@acme-payroll.co>" },
  { t: "Your card ending 4242 was declined.", v: null },
  { t: "Card on file: 4111 1111 1111 1111", v: "4111 1111 1111 1111" },
  { t: "Questions? Call +91 98765 43210", v: "+91 98765 43210" },
  { t: "Project Blue Heron invoices move to Q1.", v: null },
];
let rules = []; // {kind: "hide_line" | "show_line", text}
let once = {};  // index -> "hide" | "show"

// "value" = blur only the value; "line" = blur the whole line; "none"
function state(i) {
  const m = MAIL[i];
  if (once[i] === "hide") return "line";
  if (once[i] === "show") return "none";
  const r = rules.find((r) => r.text === m.t);
  if (r) return r.kind === "hide_line" ? "line" : "none";
  return m.v ? "value" : "none";
}

function lineHTML(m, st, cls) {
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
  if (st === "line") return `<p class="${cls} whole"><span class="pii">${esc(m.t)}</span></p>`;
  if (st === "value") {
    const k = m.t.indexOf(m.v);
    return `<p class="${cls}">${esc(m.t.slice(0, k))}<span class="pii v">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`;
  }
  return `<p class="${cls}">${esc(m.t)}</p>`;
}

const editLines = $("#editLines"), editThem = $("#editThem"), rulesLine = $("#rulesLine");
function renderEdit(flash = -1) {
  editLines.innerHTML = MAIL.map((m, i) => lineHTML(m, state(i), `ln${m.subj ? " subj" : ""}`)).join("");
  editThem.innerHTML = MAIL.map((m, i) => lineHTML(m, state(i), `ln${m.subj ? " subj" : ""}`)).join("");
  $$(".ln", editLines).forEach((l, i) => {
    l.dataset.i = i;
    l.tabIndex = 0;
    l.setAttribute("role", "button");
    l.setAttribute("aria-haspopup", "menu");
    const st = state(i);
    l.setAttribute("aria-label", `${MAIL[i].t}. ${st === "value" ? "Value hidden from the call" : st === "line" ? "Whole line hidden from the call" : "Visible to the call"}. Open menu.`);
    if (i === flash) l.animate([{ transform: "scale(1.03)" }, { transform: "none" }], { duration: 300, easing: "ease-out" });
    // in edit mode the value boxes stay readable to you; the PII class there is only for layout
    $$(".pii", l).forEach((p) => p.classList.remove("pii"));
  });
  mosaicAll(editThem);
  rulesLine.innerHTML = rules.length
    ? rules.map((r) => `${r.kind === "hide_line" ? "Always hide" : "Always show"} <b>“${r.text}”</b>`).join("<br>")
    : "No rules yet. Right-click a line on the left.";
}

const ctx = $("#ctx");
let ctxFor = -1, openY = 0;
function openMenu(i, x, y) {
  ctxFor = i; openY = scrollY;
  const st = state(i), m = MAIL[i];
  const head = st === "value" ? "Value hidden from the call" : st === "line" ? "Whole line hidden from the call" : "Visible to the call";
  const items = [[st === "none" ? "Hide this" : "Show this", "once"]];
  const r = rules.find((r) => r.text === m.t);
  if (r?.kind !== "hide_line") items.push(["Always hide this line", "hide_line"]);
  if (r?.kind !== "show_line") items.push(["Always show this line", "show_line"]);
  ctx.innerHTML = `<p>${head}</p>` + items.map(([l, a]) => `<button type="button" role="menuitem" data-a="${a}">${l}</button>`).join("");
  ctx.hidden = false;
  const b = ctx.getBoundingClientRect();
  ctx.style.left = Math.min(x, innerWidth - b.width - 8) + "px";
  ctx.style.top = Math.min(y, innerHeight - b.height - 8) + "px";
  $("button", ctx).focus({ preventScroll: true });
}
const closeMenu = () => { ctx.hidden = true; };
ctx.addEventListener("click", (e) => {
  const a = e.target.closest("button")?.dataset.a;
  if (!a) return;
  const i = ctxFor, text = MAIL[i].t;
  if (a === "once") once[i] = state(i) === "none" ? "hide" : "show";
  else { delete once[i]; rules = rules.filter((r) => r.text !== text).concat({ kind: a, text }); }
  closeMenu();
  renderEdit(i);
  $(`[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
});
ctx.addEventListener("keydown", (e) => {
  const bs = $$("button", ctx), k = bs.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); bs[(k + 1) % bs.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); bs[(k - 1 + bs.length) % bs.length].focus(); }
  if (e.key === "Tab") closeMenu();
});
const lineOf = (e) => e.target.closest?.(".ln");
editLines.addEventListener("contextmenu", (e) => { const l = lineOf(e); if (l) { e.preventDefault(); openMenu(+l.dataset.i, e.clientX, e.clientY); } });
editLines.addEventListener("click", (e) => { const l = lineOf(e); if (l) openMenu(+l.dataset.i, e.clientX, e.clientY); });
editLines.addEventListener("keydown", (e) => {
  const l = lineOf(e);
  if (!l || !["Enter", " ", "ContextMenu"].includes(e.key)) return;
  e.preventDefault();
  const r = l.getBoundingClientRect();
  openMenu(+l.dataset.i, r.left + 12, r.bottom + 4);
});
document.addEventListener("pointerdown", (e) => { if (!ctx.hidden && !ctx.contains(e.target) && !lineOf(e)) closeMenu(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !ctx.hidden) { closeMenu(); $(`[data-i="${ctxFor}"]`, editLines)?.focus(); } });
addEventListener("scroll", () => { if (Math.abs(scrollY - openY) > 60) closeMenu(); }, { passive: true });

// ------------------------------------------------------------------ reveal on scroll
function reveals() {
  const els = $$(".head, .moment, .real, .panel, .end > *");
  els.forEach((el, i) => { el.classList.add("sr"); el.style.transitionDelay = `${(i % 4) * 70}ms`; });
  if (reduced) return els.forEach((el) => el.classList.add("in"));
  const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }), { rootMargin: "0px 0px -8% 0px" });
  els.forEach((el) => io.observe(el));
}

// ------------------------------------------------------------------ boot
let rz;
addEventListener("resize", () => { clearTimeout(rz); rz = setTimeout(() => $$(".redact").forEach(mosaicAll), 150); });
reveals();
await document.fonts.ready;
$$(".redact").forEach(mosaicAll);
renderEdit();
go(0);
toastLoop();
