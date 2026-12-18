// Hush landing page. No dependencies.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const announce = (msg) => { const s = document.getElementById("srStatus"); s.textContent = ""; setTimeout(() => { s.textContent = msg; }, 60); };
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const lerp = (a, b, t) => a + (b - a) * t;
const ease = (t) => (t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const seg = (p, a, b) => ease(clamp((p - a) / (b - a)));

// ------------------------------------------------------------------ mosaic
// Draw the element's text into a canvas, average it into blocks and show the blocks scaled up:
// the same kind of mosaic Hush draws over a value. Bigger text gets bigger blocks.
const PAD = 3;
const SUN = [[226, 132, 166], [150, 124, 222], [100, 184, 152]];
// per-kind pastel sweeps for the cycling hero word
const TINTS = {
  email: [[232, 126, 166], [214, 128, 196], [176, 126, 222]],
  card: [[236, 150, 104], [230, 124, 138], [214, 150, 96]],
  id: [[102, 166, 222], [128, 146, 232], [92, 188, 200]],
  key: [[92, 180, 148], [122, 196, 132], [84, 168, 184]],
  password: [[150, 124, 222], [184, 126, 220], [124, 120, 212]],
};

function bgOf(el) {
  for (let n = el; n; n = n.parentElement) {
    const c = getComputedStyle(n).backgroundColor;
    if (c && c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
  }
  return "rgb(7, 8, 10)";
}
const rgb = (css) => (css.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number);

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
  const fs = parseFloat(cs.fontSize);
  // headline words: no backdrop, just coloured blocks over whatever is behind them
  const clear = el.classList.contains("hw");
  const BLOCK = clear ? Math.round(fs * 0.15) : Math.max(8, Math.round(fs * 0.32));
  const W = w + PAD * 2, H = clear ? Math.round(fs * 1.06) : h + PAD * 2;
  const top = clear ? (h - H) / 2 : -PAD;
  const full = document.createElement("canvas");
  full.width = W; full.height = H;
  const c = full.getContext("2d", { willReadFrequently: true });
  const bg = bgOf(el.parentElement || el);
  if (!clear) { c.fillStyle = bg; c.fillRect(0, 0, W, H); }
  c.fillStyle = cs.color;
  c.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
  const st = parseFloat(cs.fontStretch) || 100;
  if ("fontStretch" in c) c.fontStretch = st >= 110 ? "semi-expanded" : st >= 104 ? "semi-expanded" : "normal";
  c.letterSpacing = cs.letterSpacing === "normal" ? "0px" : cs.letterSpacing;
  c.textBaseline = "middle";
  const lh = parseFloat(cs.lineHeight) || fs * 1.4;
  const text = el.textContent.trim();
  // one rendered line: draw it as is (wrapping by measure would split "(415) 555-0137" early)
  const lines = el.getClientRects().length > 1 || h > lh * 1.6 ? wrap(c, text, w + 1) : [text.replace(/\s+/g, " ")];
  if (clear) c.fillText(text, PAD, H * 0.52);
  else lines.forEach((t, i) => c.fillText(t, PAD, PAD + Math.min(lh, h) * (i + 0.5)));
  const cw = Math.ceil(W / BLOCK), ch = Math.ceil(H / BLOCK);
  const src = c.getImageData(0, 0, W, H).data;
  const out = document.createElement("canvas");
  out.width = cw; out.height = ch;
  const o = out.getContext("2d");
  const img = o.createImageData(cw, ch);
  const [br, bgg, bb] = rgb(bg);
  for (let by = 0; by < ch; by++) for (let bx = 0; bx < cw; bx++) {
    let r = 0, g = 0, b = 0, a = 0, n = 0;
    for (let y = by * BLOCK; y < Math.min(H, (by + 1) * BLOCK); y++) for (let x = bx * BLOCK; x < Math.min(W, (bx + 1) * BLOCK); x++) {
      const i = (y * W + x) * 4; r += src[i]; g += src[i + 1]; b += src[i + 2]; a += src[i + 3]; n++;
    }
    const k = 1.9, j = (by * cw + bx) * 4;
    if (clear) {
      // brand pixels: a pastel sweep (blush → lilac → mint) with a little per-block jitter
      const u = clamp(bx / cw + (((bx * 7 + by * 13) % 5) - 2) * 0.035, 0, 1);
      const P = TINTS[el.dataset.tint] || SUN, [p0, p1] = u < 0.5 ? [P[0], P[1]] : [P[1], P[2]], f = u < 0.5 ? u * 2 : u * 2 - 1;
      const tr = p0[0] + (p1[0] - p0[0]) * f, tg = p0[1] + (p1[1] - p0[1]) * f, tb = p0[2] + (p1[2] - p0[2]) * f;
      img.data[j] = tr; img.data[j + 1] = tg; img.data[j + 2] = tb;
      img.data[j + 3] = clamp((a / n) * 2.2 + (a > 0 ? 40 : 0), 0, 255);
      continue;
    }
    img.data[j] = clamp(br + (r / n - br) * k, 0, 255);
    img.data[j + 1] = clamp(bgg + (g / n - bgg) * k, 0, 255);
    img.data[j + 2] = clamp(bb + (b / n - bb) * k, 0, 255);
    img.data[j + 3] = 255;
  }
  o.putImageData(img, 0, 0);
  out.className = "mz";
  Object.assign(out.style, { left: -PAD + "px", top: top + "px", width: W + "px", height: H + "px" });
  el.appendChild(out);
}
const mosaicAll = (root = document) => $$(".pii", root).forEach(mosaic);

// ------------------------------------------------------------------ one desktop, many displays
const desk = $("#desk");
$$("[data-clone]").forEach((d) => { d.innerHTML = desk.innerHTML; });
// feature cards: a pixelated twin of each window, revealed by a sweeping beam
$$(".pane").forEach((p) => {
  const w = $(".win", p), t = w.cloneNode(true);
  t.classList.add("twin", "redact"); t.setAttribute("aria-hidden", "true");
  p.insertBefore(t, $(".beam", p));
});

const fit = new ResizeObserver((es) => es.forEach((e) => {
  const box = e.target;
  if (box.classList.contains("scr")) $$(".desk", box).forEach((d) => d.style.setProperty("--s", box.clientWidth / 820));
  else $(".mini-desk", box).style.setProperty("--ms", box.clientWidth / 820);
}));
$$(".scr, .mini").forEach((b) => fit.observe(b));

// ------------------------------------------------------------------ the story: one screen, then the call
const story = $(".story"), stick = $(".stick"), head = $("#head");
const monA = $("#monA"), call = $("#call"), picker = $("#picker");
const caps = $$(".cap"), captions = $(".captions");
let geo = {};
function measure() {
  geo = { W: innerWidth, H: stick.clientHeight, D: monA.offsetWidth, h: monA.offsetHeight, cw: call.offsetWidth, ch: call.offsetHeight, headBottom: head.offsetTop + head.offsetHeight, mob: innerWidth < 820 };
}
let pinged = false;
function render() {
  const r = story.getBoundingClientRect();
  const p = clamp(-r.top / (r.height - geo.H));
  const hp = seg(p, 0, .14), rise = seg(p, .02, .2);
  const pk = seg(p, .22, .3), pick = seg(p, .31, .37), pkOut = seg(p, .39, .44);
  const callIn = seg(p, .44, .6), flip = seg(p, .8, .95);
  const { W, H, D, h, cw, ch, headBottom, mob } = geo;
  const start = headBottom + 48 + h / 2 - H / 2;
  const center = mob ? -H * .02 : -20;
  const y0 = lerp(start, center, rise);
  const tilt = reduced ? 0 : lerp(28, 6, rise);
  const m = reduced ? 0 : 1;
  let a, c;
  if (mob) {
    // phone: the screen slides up, the call slides in below it, then takes over
    const sA = lerp(1, .8, callIn);
    const yA = y0 - (h * .5) * callIn - H * .5 * flip;
    const sC = lerp(.82, 1.02, flip) * Math.min(1, (W * .92) / cw);
    const yC = lerp(H * .7, h * .32, callIn) + lerp(0, -h * .3, flip);
    a = { x: 0, y: yA, rx: tilt, ry: 0, z: 0, s: sA, o: 1 - flip };
    c = { x: 0, y: yC, rx: 0, ry: 0, z: 0, s: sC, o: callIn };
  } else {
    const fitA = Math.min(1, (H * .66) / h);
    const sA = lerp(lerp(.92, 1, rise) * fitA, .78 * fitA, callIn) * lerp(1, .82, flip);
    const xA = lerp(0, -W * .2, callIn) + lerp(0, -W * .1, flip);
    const sC = Math.min(1.08, (W * .6) / cw, (H * .7) / ch) * lerp(.8, 1, flip);
    const xC = lerp(W * .75, W * .2, callIn) + lerp(0, -W * .14, flip);
    a = { x: xA, y: y0, rx: tilt * (1 - callIn), ry: m * (lerp(0, 16, callIn) + 14 * flip), z: -260 * flip, s: sA, o: lerp(1, .5, flip) };
    c = { x: xC, y: lerp(40, -10, callIn), rx: 0, ry: m * lerp(-34, -12, callIn) * (1 - flip), z: lerp(-200, 0, callIn), s: sC, o: callIn };
  }
  monA.style.transform = `translate(-50%, -50%) translate3d(${a.x}px, ${a.y}px, ${a.z}px) rotateX(${a.rx}deg) rotateY(${a.ry}deg) scale(${a.s})`;
  monA.style.opacity = a.o;
  call.style.transform = `translate(-50%, -50%) translate3d(${c.x}px, ${c.y}px, ${c.z}px) rotateY(${c.ry}deg) scale(${c.s})`;
  call.style.opacity = c.o;
  call.style.visibility = c.o > .01 ? "visible" : "hidden";
  monA.style.setProperty("--sc", a.s);
  picker.style.setProperty("--pk", pk * (1 - pkOut));
  picker.style.setProperty("--pick", pick);
  monA.style.setProperty("--sharing", pkOut);
  stick.style.setProperty("--p", p);
  stick.style.setProperty("--hp", hp);
  stick.style.setProperty("--ga", .7 - callIn * .3);
  stick.style.setProperty("--gb", Math.max(callIn * .5, flip));
  monA.style.setProperty("--tg", rise);
  const idx = p < .22 ? 0 : p < .44 ? 1 : p < .62 ? 2 : p < .8 ? 3 : 4;
  caps.forEach((cp, i) => { const on = i === idx && p > .12; cp.classList.toggle("on", on); cp.inert = !on; });
  captions.classList.toggle("end", idx === 4);
  const wantPing = p > .63;
  if (wantPing !== pinged) { pinged = wantPing; $$(".rig .desk").forEach((d) => d.classList.toggle("pinged", pinged)); }
}
let ticking = false;
const queue = () => { if (!ticking) { ticking = true; requestAnimationFrame(() => { ticking = false; render(); }); } };
addEventListener("scroll", queue, { passive: true });

// a message arrives on your screen; the call gets it already pixelated
const MESSAGES = [
  ["Dana", "#2F6FDB", "new number is ", "(212) 555-0199"],
  ["Dev", "#7C3AED", "use my card for the offsite: ", "4242 4242 4242 4242"],
  ["Maya", "#0F7B5F", "send it to ", "maya.personal@gmail.com"],
];
let msg = 1;
async function ping() {
  $$(".rig .desk").forEach((d) => d.classList.remove("pinged"));
  await wait(reduced ? 0 : 500);
  const [who, color, text, value] = MESSAGES[msg++ % MESSAGES.length];
  $$(".rig .note").forEach((n) => {
    $(".av", n).textContent = who[0];
    $(".av", n).style.setProperty("--c", color);
    const nm = $(".who .pii", n);
    nm.textContent = who;
    mosaic(nm);
    const p = $("p:last-child", n);
    p.textContent = text;
    const v = document.createElement("span");
    v.className = "pii";
    v.textContent = value;
    p.appendChild(v);
    mosaic(v);
  });
  $$(".rig .desk").forEach((d) => d.classList.add("pinged"));
}
$("#ping").addEventListener("click", ping);

const pauseBtn = $("#pause");
function setPaused(on) {
  call.classList.toggle("paused", on);
  $("#pausedNote").hidden = !on;
  pauseBtn.setAttribute("aria-pressed", on);
  $('[data-act="pause"]').textContent = on ? "Turn redaction on" : "Turn redaction off";
  $("#menuState").textContent = on ? "Paused · the call sees blur" : "Hush – Redacted is live";
  announce(on ? "Hush paused. The call now sees a blurred screen." : "Hush resumed.");
}
pauseBtn.addEventListener("click", () => setPaused(!call.classList.contains("paused")));

// ------------------------------------------------------------------ scanner: lines fall through the beam
const tpl = $("#rows").content;
const fill = (t) => { t.append(tpl.cloneNode(true), tpl.cloneNode(true)); };
fill($("#track"));
fill($("[data-track]"));

// ------------------------------------------------------------------ choose what to hide
const picks = $("#picks");
const applyPicks = () => $$("input[data-k]", picks).forEach((i) => document.body.classList.toggle(`off-${i.dataset.k}`, !i.checked));
picks.addEventListener("change", (e) => {
  applyPicks();
  const name = e.target.closest("label").textContent.trim();
  announce(`${name}: ${e.target.checked ? "hidden from the call" : "shown to the call"}.`);
});
applyPicks();

// ------------------------------------------------------------------ view the whole page as the call
const callview = $("#callview");
function setView(call) {
  document.body.classList.toggle("redact", call);
  document.body.classList.toggle("callmode", call);
  $$(".seg button").forEach((b) => b.setAttribute("aria-pressed", (b.dataset.view === "call") === call));
  $('[data-act="view"]').setAttribute("aria-checked", call);
  callview.hidden = !call;
  announce(call ? "Showing the page as the call sees it. Private details are pixelated." : "Showing the page as you see it.");
}
$$("[data-view]").forEach((b) => b.addEventListener("click", () => setView(b.dataset.view === "call")));

// ------------------------------------------------------------------ menu bar
const clock = $("#clock");
function tick() {
  const d = new Date();
  clock.textContent = `${d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" })} ${d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`;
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
  if (act !== "edit") statusBtn.focus();
  if (act === "motion") {
    const still = document.body.classList.toggle("still");
    e.target.closest("[data-act]").setAttribute("aria-checked", still);
    announce(still ? "Page animations paused." : "Page animations playing.");
  }
  if (act === "pause") setPaused(!call.classList.contains("paused"));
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
  { t: "Questions? Call (212) 555-0199", v: "(212) 555-0199" },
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
    l.dataset.i = i;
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
  setTimeout(() => $(".ln", editLines)?.focus({ preventScroll: true }), reduced ? 0 : 700);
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

// ------------------------------------------------------------------ reveal on scroll
const rv = $$(".sec-head, .intro-line, .feat, .off-copy, .off-vis, .scan-copy, .scanner, .tile2, .edit-demo, .steps li, .faq-k, .faq-q, .orbit-c");
rv.forEach((el, i) => { el.classList.add("rv"); el.style.transitionDelay = `${(i % 3) * 80}ms`; });
const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }), { rootMargin: "0px 0px -10% 0px" });
rv.forEach((el) => io.observe(el));

// ------------------------------------------------------------------ light / dark
const themeBtn = $("#themeBtn");
const syncTheme = () => themeBtn?.setAttribute("aria-pressed", String(document.documentElement.dataset.theme === "dark"));
syncTheme();
themeBtn?.addEventListener("click", () => {
  const dark = document.documentElement.dataset.theme !== "dark";
  if (dark) document.documentElement.dataset.theme = "dark"; else delete document.documentElement.dataset.theme;
  try { localStorage.setItem("hush-theme", dark ? "dark" : "light"); } catch {}
  syncTheme(); announce(dark ? "Dark mode on" : "Dark mode off");
  requestAnimationFrame(() => mosaicAll()); // mosaics are painted from the current colours
});

// ------------------------------------------------------------------ offline switch (tile)
const offSw = $("#offlineSw");
offSw?.addEventListener("click", () => {
  const on = offSw.getAttribute("aria-checked") !== "true";
  offSw.setAttribute("aria-checked", String(on));
  announce(on ? "Never go online is on" : "Never go online is off");
});

// ------------------------------------------------------------------ offline band: a Wi-Fi switch that really flips
const wifiSw = $("#wifiSw");
wifiSw?.addEventListener("click", () => {
  const on = wifiSw.getAttribute("aria-checked") !== "true";
  wifiSw.setAttribute("aria-checked", String(on));
  $("#wifiSub").textContent = on ? "On" : "Off";
  $("#hushSub").textContent = on ? "Checking every frame on this Mac" : "Still checking every frame on this Mac";
  announce(on ? "Wi-Fi on. Hush is checking every frame on this Mac." : "Wi-Fi off. Hush is still checking every frame on this Mac.");
});

// ------------------------------------------------------------------ top bar: highlight the section in view
{
  const links = $$(".bar nav a[href^='#']");
  const secs = links.map((a) => $(a.getAttribute("href"))).filter(Boolean);
  const spy = () => {
    const y = innerHeight * 0.35;
    let cur = null;
    for (const s of secs) { const r = s.getBoundingClientRect(); if (r.top <= y && r.bottom > y) cur = s; }
    links.forEach((a) => {
      const on = cur && a.getAttribute("href") === "#" + cur.id;
      a.classList.toggle("on", !!on);
      if (on) a.setAttribute("aria-current", "true"); else a.removeAttribute("aria-current");
    });
  };
  let tick = false;
  addEventListener("scroll", () => { if (!tick) { tick = true; requestAnimationFrame(() => { spy(); tick = false; }); } }, { passive: true });
  spy();
}

// ------------------------------------------------------------------ closing CTA: a sky pill opens from a hairline
{
  const pill = $(".cta-pill"), v = pill?.querySelector("video");
  if (pill) {
    const pio = new IntersectionObserver((es) => es.forEach((e) => {
      if (e.isIntersecting) {
        if (v && !v.src) { v.src = v.dataset.src; }
        pill.classList.add("open");
        if (v && !reduced) v.play().catch(() => {});
      } else if (v) v.pause();
    }), { threshold: 0.4 });
    pio.observe(pill);
  }
}

// ------------------------------------------------------------------ footer game: cloud hop
{
  const cv = $("#hop");
  if (cv) {
    cv.tabIndex = 0;
    const g = cv.getContext("2d");
    const cloud = new Image(); cloud.src = "assets/hush.svg";
    const COLS = ["#E896B2", "#A48CE6", "#76C4A8", "#F3C98B", "#8FB8E8"];
    const pad4 = (n) => String(Math.floor(n)).padStart(4, "0");
    const bestEl = $("#gBest"), nowEl = $("#gNow");
    let best = +(localStorage.getItem("hush-hop") || 0); bestEl.textContent = pad4(best);
    let W = 0, H = 0, dpr = 1, st, raf = 0, last = 0;
    const size = () => {
      dpr = Math.min(2, devicePixelRatio || 1); W = cv.clientWidth; H = cv.clientHeight;
      cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); g.setTransform(dpr, 0, 0, dpr, 0, 0);
      if (!raf) draw();
    };
    const reset = () => { st = { run: false, over: false, y: 0, vy: 0, t: 0, score: 0, speed: 330, obs: [], next: 900 }; };
    const ground = () => H - 30;
    const S = () => Math.min(64, H * 0.34); // cloud size
    function block(o) {
      const b = o.px;
      for (let r = 0; r < o.rows; r++) for (let c = 0; c < o.cols; c++) {
        g.fillStyle = COLS[(o.seed + r * 3 + c * 7) % COLS.length]; g.globalAlpha = 0.55 + ((o.seed + r + c) % 3) * 0.15;
        g.fillRect(o.x + c * b, ground() - (r + 1) * b, b - 1, b - 1);
      }
      g.globalAlpha = 1;
    }
    function draw() {
      g.clearRect(0, 0, W, H);
      g.strokeStyle = "rgba(31,35,64,.14)"; g.setLineDash([10, 8]); g.lineDashOffset = st.t * st.speed % 18;
      g.beginPath(); g.moveTo(0, ground() + 0.5); g.lineTo(W, ground() + 0.5); g.stroke(); g.setLineDash([]);
      st.obs.forEach(block);
      const s = S();
      if (cloud.complete) g.drawImage(cloud, 70, ground() - s - st.y + 6, s, s);
      if (!st.run) {
        const msg = st.over ? "Caught! Tap or press space to try again" : "Tap or press space to start";
        g.font = "500 15px 'Mona Sans', sans-serif"; const tw = g.measureText(msg).width;
        g.fillStyle = "#fff"; g.beginPath(); g.roundRect(W / 2 - tw / 2 - 18, H / 2 - 20, tw + 36, 40, 20); g.fill();
        g.fillStyle = "#1F2340"; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(msg, W / 2, H / 2 + 1); g.textAlign = "start";
      }
    }
    function step(now) {
      const dt = Math.min(0.033, (now - last) / 1000); last = now;
      st.t += dt; st.speed += dt * 9; st.score += dt * 10;
      st.vy -= 2300 * dt; st.y = Math.max(0, st.y + st.vy * dt); if (st.y === 0) st.vy = 0;
      st.next -= st.speed * dt;
      if (st.next <= 0) {
        const px = Math.max(8, Math.round(H * 0.06)), rows = 2 + (Math.random() * 3 | 0), cols = 2 + (Math.random() * 2 | 0);
        st.obs.push({ x: W + 10, px, rows, cols, seed: Math.random() * 20 | 0 });
        st.next = 380 + Math.random() * 520;
      }
      st.obs.forEach((o) => { o.x -= st.speed * dt; });
      st.obs = st.obs.filter((o) => o.x + o.cols * o.px > 0);
      const s = S(), cx0 = 70 + s * 0.18, cx1 = 70 + s * 0.82, cy = st.y + s * 0.2;
      const hit = st.obs.some((o) => o.x < cx1 && o.x + o.cols * o.px > cx0 && o.rows * o.px > cy);
      nowEl.textContent = pad4(st.score);
      if (hit) {
        st.run = false; st.over = true;
        if (st.score > best) { best = st.score; localStorage.setItem("hush-hop", String(Math.floor(best))); bestEl.textContent = pad4(best); }
        announce(`Score ${Math.floor(st.score)}`); raf = 0; draw(); return;
      }
      draw(); raf = requestAnimationFrame(step);
    }
    const jump = () => {
      if (!st.run) { const b = st.over; reset(); if (b) st.over = false; st.run = true; last = performance.now(); raf = requestAnimationFrame(step); }
      if (st.y === 0) st.vy = 760;
    };
    cv.addEventListener("pointerdown", (e) => { if (e.pointerType !== "mouse") e.preventDefault(); jump(); });
    cv.addEventListener("keydown", (e) => { if (e.code === "Space" || e.code === "ArrowUp") { e.preventDefault(); jump(); } });
    reset(); cloud.onload = () => { if (!raf) draw(); };
    new ResizeObserver(size).observe(cv); size();
  }
}

// ------------------------------------------------------------------ boot
let lastW = innerWidth, rz;
addEventListener("resize", () => {
  measure(); render();
  if (innerWidth === lastW) return; // mobile URL bar
  lastW = innerWidth;
  clearTimeout(rz);
  rz = setTimeout(() => mosaicAll(), 150);
});
measure(); render();
await document.fonts.ready;
measure(); render();
mosaicAll();
renderEdit();
await wait(reduced ? 0 : 700);
const word = $("#heroWord");
word.classList.add("wipe");
await wait(reduced ? 0 : 1100);
word.classList.add("done");

// ------------------------------------------------------------------ hero word: cycle through kinds
{
  const hw = $(".pii.hw", word);
  const WORDS = [["card", "card numbers"], ["email", "emails"], ["id", "SSNs"], ["key", "API keys"], ["password", "passwords"]];
  let i = 0, held = false;
  const hold = (v) => () => { held = v; };
  ["pointerenter", "focus"].forEach((ev) => word.addEventListener(ev, hold(true)));
  ["pointerleave", "blur"].forEach((ev) => word.addEventListener(ev, hold(false)));
  const swap = async () => {
    if (held || document.hidden || scrollY > innerHeight * 0.6 || document.body.classList.contains("callmode")) return;
    i = (i + 1) % WORDS.length;
    const [tint, text] = WORDS[i];
    const w0 = word.offsetWidth;
    word.classList.add("swap");
    await wait(220);
    hw.firstChild.nodeValue = text;
    hw.dataset.tint = tint;
    word.style.width = "";
    const w1 = word.offsetWidth;
    word.style.width = w0 + "px";
    word.offsetWidth; // reflow so the width animates
    word.style.width = w1 + "px";
    await wait(460);
    mosaic(hw);
    word.classList.remove("wipe", "swap");
    word.offsetWidth;
    word.classList.add("wipe");
    await wait(500);
    word.style.width = "";
  };
  if (!reduced) setInterval(swap, 3500);
}
