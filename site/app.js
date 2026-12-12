// Veil landing page. No dependencies.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------------ mosaic
// Draws the element's text to a canvas, averages it into blocks and shows the
// blocks scaled up with nearest-neighbour: the same kind of mosaic Veil draws.
const BLOCK = 7;
const PAD = 3;

function bgOf(el) {
  for (let n = el; n; n = n.parentElement) {
    const c = getComputedStyle(n).backgroundColor;
    if (c && c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
  }
  return "#ffffff";
}

function rgb(css) {
  const m = css.match(/[\d.]+/g) || [255, 255, 255];
  return m.slice(0, 3).map(Number);
}

function wrap(ctx, text, max) {
  const words = text.split(/\s+/);
  const lines = [];
  let cur = "";
  for (let w of words) {
    // a word wider than the line (keys, tokens) wraps by character, like overflow-wrap: anywhere
    while (ctx.measureText(w).width > max && w.length > 1) {
      let k = w.length - 1;
      while (k > 1 && ctx.measureText((cur ? cur + " " : "") + w.slice(0, k)).width > max) k--;
      if (cur && ctx.measureText(cur + " " + w.slice(0, k)).width > max) { lines.push(cur); cur = ""; continue; }
      lines.push((cur ? cur + " " : "") + w.slice(0, k));
      cur = ""; w = w.slice(k);
    }
    const t = cur ? cur + " " + w : w;
    if (ctx.measureText(t).width > max && cur) { lines.push(cur); cur = w; } else cur = t;
  }
  if (cur) lines.push(cur);
  return lines;
}

function mosaic(el) {
  el.querySelector(":scope > canvas.mz")?.remove();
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
  const pl = parseFloat(cs.paddingLeft), pr = parseFloat(cs.paddingRight), pt = parseFloat(cs.paddingTop);
  const lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.35;
  const lines = wrap(c, el.textContent.trim(), w - pl - pr + 1);
  lines.forEach((t, i) => c.fillText(t, PAD + pl, PAD + pt + lh * (i + 0.5)));

  const cw = Math.ceil(W / BLOCK), ch = Math.ceil(H / BLOCK);
  const src = c.getImageData(0, 0, W, H).data;
  const out = document.createElement("canvas");
  out.width = cw; out.height = ch;
  const o = out.getContext("2d");
  const img = o.createImageData(cw, ch);
  const [br, bgc, bb] = rgb(bg);
  for (let by = 0; by < ch; by++) {
    for (let bx = 0; bx < cw; bx++) {
      let r = 0, g = 0, b = 0, n = 0;
      for (let y = by * BLOCK; y < Math.min(H, (by + 1) * BLOCK); y++) {
        for (let x = bx * BLOCK; x < Math.min(W, (bx + 1) * BLOCK); x++) {
          const i = (y * W + x) * 4;
          r += src[i]; g += src[i + 1]; b += src[i + 2]; n++;
        }
      }
      // push each block away from the background so the mosaic reads as "something was here"
      const k = 1.9, j = (by * cw + bx) * 4;
      img.data[j] = Math.max(0, Math.min(255, br + (r / n - br) * k));
      img.data[j + 1] = Math.max(0, Math.min(255, bgc + (g / n - bgc) * k));
      img.data[j + 2] = Math.max(0, Math.min(255, bb + (b / n - bb) * k));
      img.data[j + 3] = 255;
    }
  }
  o.putImageData(img, 0, 0);
  out.className = "mz";
  Object.assign(out.style, { left: -PAD + "px", top: -PAD + "px", width: cw * BLOCK + "px", height: ch * BLOCK + "px" });
  el.appendChild(out);
}

const mosaicAll = (root) => $$(".pii", root).forEach(mosaic);

// ------------------------------------------------------------------ nav
const nav = $(".nav");
addEventListener("scroll", () => nav.classList.toggle("scrolled", scrollY > 8), { passive: true });

// ------------------------------------------------------------------ hero
const PEOPLE = { Meera: "#C24A2C", Kabir: "#2E6F8E", Ana: "#6B7F3A" };
const SCRIPT = [
  ["Meera", "3:51", "Demo at 4. I'll share my screen from the war room.", false],
  ["Kabir", "3:52", "staging login is DB_PASSWORD=tq7-Harbor-91", true],
  ["Meera", "3:52", "customer on the call: rahul.sharma@acmecorp.com", true],
  ["Ana", "3:53", "his number if the link breaks: +91 98765 43210", true],
  ["Kabir", "3:54", "test card 4111 1111 1111 1111, any expiry", true],
  ["Ana", "3:55", "and the key: sk-proj-8Ik2mQ9xLr4TZw", true],
  ["Meera", "3:56", "perfect. see you all at 4", false],
];

const you = $("#heroYou"), them = $("#heroThem");
const tpl = $("#chatTpl");
you.append(tpl.content.cloneNode(true));
them.append(tpl.content.cloneNode(true));
$(".win", them).classList.add("redact");
const feedYou = $("[data-feed]", you), feedThem = $("[data-feed]", them);
const checkTime = $("#checkTime");

function msgEl([who, time, text, priv]) {
  const m = document.createElement("div");
  m.className = "msg";
  m.innerHTML = `<span class="av"></span><p class="who"></p><p class="txt"></p>`;
  const av = m.children[0];
  av.textContent = who[0];
  av.style.background = PEOPLE[who];
  m.children[1].innerHTML = `${who}<small>${time} PM</small>`;
  m.children[2].textContent = text;
  if (priv) m.children[2].classList.add("pii");
  return m;
}

function trim(feed) {
  while (feed.children.length > 6) feed.firstElementChild.remove();
}

async function post(line, instant) {
  feedYou.append(msgEl(line));
  trim(feedYou);
  // viewers get the frame only after Veil has checked it
  const ms = instant ? 0 : 150 + Math.round(Math.random() * 130);
  if (!instant) { checkTime.textContent = "checking…"; await wait(ms); }
  const m = msgEl(line);
  feedThem.append(m);
  trim(feedThem);
  $$(".pii", m).forEach(mosaic);
  checkTime.textContent = instant ? "checked" : `checked · ${ms} ms`;
}

async function runChat() {
  for (;;) {
    feedYou.replaceChildren(); feedThem.replaceChildren();
    for (const l of SCRIPT.slice(0, 3)) await post(l, true);
    if (reduced) { for (const l of SCRIPT.slice(3)) await post(l, true); return; }
    for (const l of SCRIPT.slice(3)) { await wait(1900); await post(l, false); }
    await wait(5200);
  }
}

// wipe
const wipe = $("#wipe"), range = $("#wipeRange");
let touched = false;
const setPos = (v) => wipe.style.setProperty("--pos", v + "%");
range.addEventListener("input", () => { touched = true; setPos(range.value); });
async function sweep() {
  if (reduced) return;
  await wait(1400);
  const keys = [58, 24, 80, 58];
  for (let k = 1; k < keys.length; k++) {
    const a = keys[k - 1], b = keys[k], dur = 900;
    const t0 = performance.now();
    await new Promise((done) => {
      const step = (t) => {
        if (touched) return done();
        const p = Math.min(1, (t - t0) / dur);
        const e = p < .5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2;
        const v = a + (b - a) * e;
        setPos(v); range.value = v;
        p < 1 ? requestAnimationFrame(step) : done();
      };
      requestAnimationFrame(step);
    });
    if (touched) return;
    await wait(250);
  }
}

// ------------------------------------------------------------------ problem cards
$$(".card").forEach((card) => {
  const mini = $(".mini", card), btn = $(".flip", card);
  btn.addEventListener("click", () => {
    const on = !mini.classList.contains("redact");
    if (on) mosaicAll(mini);
    mini.classList.toggle("redact", on);
    btn.setAttribute("aria-pressed", on);
    btn.textContent = on ? "See your view" : "See their view";
  });
});

// ------------------------------------------------------------------ edit mode demo
const MAIL = [
  { t: "Invoice #2291 is overdue", cls: "subject", why: null },
  { t: "From: Billing <accounts@acme-payroll.co>", why: "email" },
  { t: "Hi Rahul, your card ending 4242 was declined.", why: null },
  { t: "Card on file: 4111 1111 1111 1111", why: "card" },
  { t: "Questions? Call +91 98765 43210", why: "phone" },
  { t: "Project Blue Heron invoices move to Q1.", why: null },
  { t: "Thanks, the Finance team", why: null },
];
let rules = [];
let oneoff = {};
let lastRule = -1;

function verdict(i) {
  const text = MAIL[i].t;
  if (i in oneoff) return { hide: oneoff[i], why: oneoff[i] ? "hidden by you" : "shown by you" };
  const r = rules.find((r) => r.text === text);
  if (r) return { hide: r.kind === "hide_line", why: r.kind === "hide_line" ? "hidden by you" : "shown by you" };
  return { hide: !!MAIL[i].why, why: MAIL[i].why };
}

const editLines = $("#editLines"), themLines = $("#editThemLines"), rulesOut = $("#rulesOut");

function renderEdit(flash = -1) {
  editLines.replaceChildren();
  themLines.replaceChildren();
  MAIL.forEach((m, i) => {
    const v = verdict(i);
    const a = document.createElement("p");
    a.className = `ln ${m.cls || ""} ${v.hide ? "hidden" : ""} ${i === flash ? "flash" : ""}`;
    a.textContent = m.t;
    a.tabIndex = 0;
    a.dataset.i = i;
    a.setAttribute("role", "button");
    a.setAttribute("aria-haspopup", "menu");
    a.setAttribute("aria-label", `${m.t}. ${v.hide ? "Hidden from viewers" : "Visible to viewers"}. Open menu.`);
    editLines.append(a);
    const b = document.createElement("p");
    b.className = `ln ${m.cls || ""} ${v.hide ? "pii" : ""}`;
    b.textContent = m.t;
    themLines.append(b);
  });
  mosaicAll(themLines);
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
  const body = rules.length
    ? rules.map((r, i) => `    <span class="${i === lastRule ? "new" : ""}">{ <span class="k">"kind"</span>: "${r.kind}", <span class="k">"text"</span>: "${esc(r.text)}" }</span>`).join(",\n")
    : "    <span style=\"opacity:.5\">// right-click a line to add a rule</span>";
  rulesOut.innerHTML = `{\n  <span class="k">"enabled"</span>: true,\n  <span class="k">"rules"</span>: [\n${body}\n  ]\n}`;
}

const ctx = $("#ctx");
let ctxFor = -1;

let openY = 0;
function openMenu(i, x, y) {
  ctxFor = i;
  openY = scrollY;
  const v = verdict(i);
  const line = MAIL[i].t;
  const ruled = rules.find((r) => r.text === line);
  const head = v.hide ? `Hidden from viewers (${v.why})` : v.why ? `Visible to viewers (${v.why})` : "Visible to viewers";
  const items = [[v.hide ? "Show this" : "Hide this", "once"]];
  if (ruled?.kind !== "hide_line") items.push(["Always hide this line", "hide_line"]);
  if (ruled?.kind !== "show_line") items.push(["Always show this line", "show_line"]);
  ctx.innerHTML = `<p>${head}</p>` + items.map(([l, a]) => `<button type="button" role="menuitem" data-a="${a}">${l}</button>`).join("");
  ctx.hidden = false;
  const r = ctx.getBoundingClientRect();
  ctx.style.left = Math.min(x, innerWidth - r.width - 8) + "px";
  ctx.style.top = Math.min(y, innerHeight - r.height - 8) + "px";
  $("button", ctx).focus({ preventScroll: true });
}

function closeMenu(refocus) {
  if (ctx.hidden) return;
  ctx.hidden = true;
  if (refocus) $(`[data-i="${ctxFor}"]`, editLines)?.focus({ preventScroll: true });
}

ctx.addEventListener("click", (e) => {
  const a = e.target.closest("button")?.dataset.a;
  if (!a) return;
  const i = ctxFor, text = MAIL[i].t;
  if (a === "once") {
    oneoff[i] = !verdict(i).hide;
    lastRule = -1;
  } else {
    delete oneoff[i];
    rules = rules.filter((r) => r.text !== text);
    rules.push({ kind: a, text });
    lastRule = rules.length - 1;
  }
  closeMenu(false);
  renderEdit(i);
  $(`[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
});

ctx.addEventListener("keydown", (e) => {
  const btns = $$("button", ctx), k = btns.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); btns[(k + 1) % btns.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); btns[(k - 1 + btns.length) % btns.length].focus(); }
  if (e.key === "Tab") closeMenu(false);
});

const lineFrom = (e) => e.target.closest(".ln");
editLines.addEventListener("contextmenu", (e) => {
  const l = lineFrom(e);
  if (!l) return;
  e.preventDefault();
  openMenu(+l.dataset.i, e.clientX, e.clientY);
});
editLines.addEventListener("click", (e) => {
  const l = lineFrom(e);
  if (l) openMenu(+l.dataset.i, e.clientX, e.clientY);
});
editLines.addEventListener("keydown", (e) => {
  const l = lineFrom(e);
  if (!l || !["Enter", " ", "ContextMenu"].includes(e.key)) return;
  e.preventDefault();
  const r = l.getBoundingClientRect();
  openMenu(+l.dataset.i, r.left + 12, r.bottom + 4);
});
document.addEventListener("pointerdown", (e) => { if (!ctx.hidden && !ctx.contains(e.target) && !lineFrom(e)) closeMenu(false); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeMenu(true); });
addEventListener("scroll", () => { if (Math.abs(scrollY - openY) > 60) closeMenu(false); }, { passive: true });
$("#resetRules").addEventListener("click", () => { rules = []; oneoff = {}; lastRule = -1; renderEdit(); });

// ------------------------------------------------------------------ safety thumbs
const autos = () => $$("[data-auto]").forEach((t) => { t.classList.add("redact"); mosaicAll(t); });

// ------------------------------------------------------------------ scroll reveal
function reveals() {
  const targets = $$(".section-head, .card, .steps li, .edit-demo .pane, .states figure, .num-grid > div, .cov > div, .qa details, .faq h2");
  targets.forEach((t) => {
    t.classList.add("sr");
    const sibs = [...t.parentElement.children].filter((c) => c.matches(t.tagName.toLowerCase() + ", ." + [...t.classList][0]));
    t.style.setProperty("--i", Math.max(0, sibs.indexOf(t)) % 4);
  });
  if (reduced || !("IntersectionObserver" in window)) return targets.forEach((t) => t.classList.add("in"));
  const io = new IntersectionObserver((es) => es.forEach((e) => {
    if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
  }), { rootMargin: "0px 0px -8% 0px" });
  targets.forEach((t) => io.observe(t));
}

// ------------------------------------------------------------------ boot
let rz;
addEventListener("resize", () => {
  clearTimeout(rz);
  rz = setTimeout(() => $$(".redact").forEach(mosaicAll), 150);
});

reveals();
await document.fonts.ready;
renderEdit();
autos();
runChat();
sweep();
