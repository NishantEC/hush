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
  if (!el.getClientRects().length) return;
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
  Object.assign(out.style, { left: -PAD + "px", top: -PAD + "px", width: W + "px", height: H + "px" });
  el.appendChild(out);
}
const mosaicAll = (root = document) => $$(".pii", root).forEach(mosaic);

// ------------------------------------------------------------------ the two displays
// One desktop, drawn once. The call's display and the three small states are copies of it.
const desk = $("#desk");
const deskCall = $("#deskCall");
const displays = $("#displays");
deskCall.innerHTML = desk.innerHTML;
$$("[data-clone]").forEach((d) => { d.innerHTML = desk.innerHTML; });

// scale the 820×512 desktops to whatever width their frame has
const fit = new ResizeObserver((es) => es.forEach((e) => {
  const box = e.target;
  if (box.classList.contains("screen")) $(".desk", box).style.setProperty("--s", (box.clientWidth - 14) / 820);
  else $(".mini-desk", box).style.setProperty("--ms", box.clientWidth / 820);
}));
$$(".screen, .mini").forEach((b) => fit.observe(b));

// a message arrives on this Mac; the call gets it already pixelated
const MESSAGES = [
  ["Rhea", "#2F6FDB", "new number is ", "+91 98765 43210"],
  ["Dev", "#7C3AED", "use my card for the offsite: ", "4242 4242 4242 4242"],
  ["Maya", "#0F7B5F", "send it to ", "maya.personal@gmail.com"],
];
let msg = 0;
async function ping() {
  displays.classList.remove("ping");
  await wait(reduced ? 0 : 450);
  const [who, color, text, value] = MESSAGES[msg++ % MESSAGES.length];
  $$(".note", displays).forEach((n) => {
    $(".av", n).textContent = who[0];
    $(".av", n).style.setProperty("--c", color);
    $("b:not(.av)", n).textContent = who;
    const p = $("p:last-child", n);
    p.textContent = text;
    const v = document.createElement("span");
    v.className = "pii";
    v.textContent = value;
    p.appendChild(v);
    mosaic(v);
  });
  displays.classList.add("ping");
}
$("#ping").addEventListener("click", ping);

// pausing: the call gets a blurred screen, never the raw one
const pauseBtn = $("#pause");
function setPaused(on) {
  displays.classList.toggle("paused", on);
  $("#pausedNote").hidden = !on;
  pauseBtn.setAttribute("aria-pressed", on);
  pauseBtn.textContent = on ? "Resume Veil" : "Pause Veil";
  $('[data-act="pause"]').textContent = on ? "Resume Veil" : "Pause Veil";
  $("#menuState").textContent = on ? "Paused · the call sees blur" : "Veil – Redacted is live";
}
pauseBtn.addEventListener("click", () => setPaused(!displays.classList.contains("paused")));

// ------------------------------------------------------------------ view the whole page as the call
const callview = $("#callview");
function setView(call) {
  document.body.classList.toggle("redact", call);
  document.body.classList.toggle("callmode", call);
  $$(".seg button").forEach((b) => b.setAttribute("aria-pressed", (b.dataset.view === "call") === call));
  $('[data-act="view"]').setAttribute("aria-checked", call);
  callview.hidden = !call;
}
$$("[data-view]").forEach((b) => b.addEventListener("click", () => setView(b.dataset.view === "call")));

// ------------------------------------------------------------------ menu bar
const clock = $("#clock");
function tick() {
  const d = new Date();
  const day = d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
  const time = d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  clock.textContent = `${day} ${time}`;
}
tick();
setInterval(tick, 15000);

const statusBtn = $("#statusBtn"), statusMenu = $("#statusMenu");
const items = () => $$("button, a", statusMenu);
function menu(open) {
  statusMenu.hidden = !open;
  statusBtn.setAttribute("aria-expanded", open);
  if (open) items()[0].focus();
}
statusBtn.addEventListener("click", () => menu(statusMenu.hidden));
statusMenu.addEventListener("click", (e) => {
  const act = e.target.closest("[data-act]")?.dataset.act;
  if (!act) return;
  menu(false);
  if (act === "pause") setPaused(!displays.classList.contains("paused"));
  if (act === "view") setView(!document.body.classList.contains("callmode"));
  if (act === "edit") openEdit();
});
statusMenu.addEventListener("keydown", (e) => {
  const list = items(), k = list.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); list[(k + 1) % list.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); list[(k - 1 + list.length) % list.length].focus(); }
  if (e.key === "Tab") menu(false);
});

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

// "value" = hide only the value; "line" = hide the whole line; "none"
function state(i) {
  const m = MAIL[i];
  if (once[i] === "hide") return "line";
  if (once[i] === "show") return "none";
  const r = rules.find((r) => r.text === m.t);
  if (r) return r.kind === "hide_line" ? "line" : "none";
  return m.v ? "value" : "none";
}

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
function lineHTML(m, st) {
  const cls = `ln${m.subj ? " subj" : ""}`;
  if (st === "line") return `<p class="${cls} whole"><span class="pii">${esc(m.t)}</span></p>`;
  if (st === "value") {
    const k = m.t.indexOf(m.v);
    return `<p class="${cls}">${esc(m.t.slice(0, k))}<span class="pii v">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`;
  }
  return `<p class="${cls}">${esc(m.t)}</p>`;
}

const editLines = $("#editLines"), editThem = $("#editThem"), rulesLine = $("#rulesLine");
const say = { value: "Value hidden from the call", line: "Whole line hidden from the call", none: "Visible to the call" };
function renderEdit(flash = -1) {
  const html = MAIL.map((m, i) => lineHTML(m, state(i))).join("");
  editLines.innerHTML = html;
  editThem.innerHTML = html;
  $$(".ln", editLines).forEach((l, i) => {
    Object.assign(l.dataset, { i });
    l.tabIndex = 0;
    l.setAttribute("role", "button");
    l.setAttribute("aria-haspopup", "menu");
    l.setAttribute("aria-label", `${MAIL[i].t}. ${say[state(i)]}. Open menu.`);
    if (i === flash && !reduced) l.animate([{ transform: "scale(1.03)" }, { transform: "none" }], { duration: 300, easing: "ease-out" });
    // in edit mode the boxes stay readable to you; .pii there only marks the box
    $$(".pii", l).forEach((p) => p.classList.remove("pii"));
  });
  mosaicAll(editThem);
  rulesLine.innerHTML = rules.length
    ? rules.map((r) => `${r.kind === "hide_line" ? "Always hide" : "Always show"} <b>“${esc(r.text)}”</b>`).join("<br>")
    : "No rules yet.";
}

const ctx = $("#ctx");
let ctxFor = -1, openY = 0;
function openMenu(i, x, y) {
  ctxFor = i; openY = scrollY;
  const st = state(i), m = MAIL[i];
  const acts = [[st === "none" ? "Hide this" : "Show this", "once"]];
  const r = rules.find((r) => r.text === m.t);
  if (r?.kind !== "hide_line") acts.push(["Always hide this line", "hide_line"]);
  if (r?.kind !== "show_line") acts.push(["Always show this line", "show_line"]);
  ctx.innerHTML = `<p>${say[st]}</p>` + acts.map(([l, a]) => `<button type="button" role="menuitem" data-a="${a}">${l}</button>`).join("");
  ctx.hidden = false;
  const b = ctx.getBoundingClientRect();
  ctx.style.left = Math.max(8, Math.min(x, innerWidth - b.width - 8)) + "px";
  ctx.style.top = Math.max(8, Math.min(y, innerHeight - b.height - 8)) + "px";
  $("button", ctx).focus({ preventScroll: true });
}
const closeCtx = () => { ctx.hidden = true; };
ctx.addEventListener("click", (e) => {
  const a = e.target.closest("button")?.dataset.a;
  if (!a) return;
  const i = ctxFor, text = MAIL[i].t;
  if (a === "once") once[i] = state(i) === "none" ? "hide" : "show";
  else { delete once[i]; rules = rules.filter((r) => r.text !== text).concat({ kind: a, text }); }
  closeCtx();
  renderEdit(i);
  $(`[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
});
ctx.addEventListener("keydown", (e) => {
  const bs = $$("button", ctx), k = bs.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); bs[(k + 1) % bs.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); bs[(k - 1 + bs.length) % bs.length].focus(); }
  if (e.key === "Tab") closeCtx();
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
addEventListener("scroll", () => { if (Math.abs(scrollY - openY) > 60) closeCtx(); }, { passive: true });

function openEdit() {
  $("#fix").scrollIntoView({ behavior: reduced ? "auto" : "smooth", block: "start" });
  setTimeout(() => $(".ln", editLines)?.focus({ preventScroll: true }), reduced ? 0 : 600);
}

// ------------------------------------------------------------------ global keys and clicks
document.addEventListener("pointerdown", (e) => {
  if (!ctx.hidden && !ctx.contains(e.target) && !lineOf(e)) closeCtx();
  if (!statusMenu.hidden && !e.target.closest(".status")) menu(false);
});
document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.altKey && e.code === "KeyR") { e.preventDefault(); openEdit(); return; }
  if (e.key !== "Escape") return;
  if (!ctx.hidden) { closeCtx(); $(`[data-i="${ctxFor}"]`, editLines)?.focus(); }
  else if (!statusMenu.hidden) { menu(false); statusBtn.focus(); }
  else if (document.body.classList.contains("callmode")) setView(false);
});

// ------------------------------------------------------------------ boot
let rz, lastW = innerWidth;
addEventListener("resize", () => {
  if (innerWidth === lastW) return; // mobile URL bar
  lastW = innerWidth;
  clearTimeout(rz);
  rz = setTimeout(() => mosaicAll(), 150);
});
await document.fonts.ready;
mosaicAll();
renderEdit();
await wait(reduced ? 0 : 1400);
displays.classList.add("ping");
