(() => {
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const RM = matchMedia("(prefers-reduced-motion: reduce)").matches;
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/* ------------------------------------------------------------------ data: one slide per kind */
// [k:value] marks a private value inside a line.
const KINDS = [
  { k: "email", tab: "Emails", word: "Emails", say: "emails", title: "Mail — Inbox",
    lines: ["<b>Offer letter, final draft</b>", "From: People Ops &lt;[email:people-ops@northwind.io]&gt;", "To: [email:sarah.chen@northwind.io]", "Cc: [email:legal@northwind.io]", "Looping in legal before Friday."],
    chips: ["maya@northwind.io", "jake.r@acme.co", "hr@northwind.io", "dana.k@gmail.com", "billing@acme.co", "ops@northwind.io", "sarah@chen.dev"] },
  { k: "card", tab: "Cards", word: "Cards", say: "card numbers", title: "Checkout — Order 2291",
    lines: ["<b>Payment</b>", "Card number [card:4111 1111 1111 1111]", "Expires 08/29 · ZIP 10013", "Saved card [card:5500 0000 0000 0004]", "Total $1,240.00"],
    chips: ["4111 1111 1111", "5500 0000 0000", "3782 822463 10005", "6011 1111 1111", "4242 4242 4242", "5105 1051 0510", "4000 0566 5566"] },
  { k: "phone", tab: "Phones", word: "Phones", say: "phone numbers", title: "Messages",
    lines: ["<b>Jake</b> · 10:41", "Call me on [phone:(212) 555-0199]", "<b>Dana</b> · 10:42", "Or my desk, [phone:(646) 555-0142]", "Front desk is [phone:(415) 555-0137]"],
    chips: ["(212) 555-0199", "(646) 555-0142", "(415) 555-0137", "+1 312 555 0110", "(718) 555-0168", "(305) 555-0123", "(617) 555-0191"] },
  { k: "key", tab: "Keys", word: "Keys", say: "API keys", title: "Terminal — .env", mono: true,
    lines: ["<span class='mut'>$</span> cat .env", "STRIPE_SECRET=[key:sk_live_9fQ2xLm7Rv3TbW8n]", "GITHUB_TOKEN=[key:ghp_4Kd8Qz1Lm0Xv7TnR2pWs]", "SLACK_BOT=[key:xoxb-2290-8812-Qm7v]", "AWS_REGION=us-east-1"],
    chips: ["sk_live_9fQ2xLm7", "ghp_4Kd8Qz1Lm0", "xoxb-2290-8812", "AKIA4QX7ZP2M", "sk_test_51Hf", "glpat-7Hq2Xv", "AIzaSyB8-1kQ"] },
  { k: "id", tab: "SSN & IDs", word: "SSNs", say: "Social Security numbers", title: "Chart — Patient summary",
    lines: ["<b>Patient summary</b>", "SSN: [id:078-05-1120]", "DOB: [id:04/12/1988]", "MRN: [id:00482113] · Member ID: [id:XGH4482019]", "Plan: follow-up in 6 weeks"],
    chips: ["078-05-1120", "04/12/1988", "MRN 00482113", "XGH4482019", "219-09-9999", "11/03/1975", "ID 55120934"] },
  { k: "password", tab: "Passwords", word: "Secrets", say: "passwords", title: "Notes — Onboarding",
    lines: ["<b>New laptop setup</b>", "Wi-Fi: Northwind-Guest", "password: [password:Tr0ub4dor&amp;3]", "Portal temp password: [password:Blue-Heron-77!]", "Door code changes Monday."],
    chips: ["Tr0ub4dor&3", "Blue-Heron-77!", "hunter2-prod", "S3cure!Pass", "q7#Lm2v9", "Winter2026!", "p@ssw0rd-old"] },
  { k: "name", tab: "Names", word: "Names", say: "names", title: "Slack — #care-team",
    lines: ["<b>#care-team</b>", "[name:Emily Carter] is booked for 3 pm.", "Seen by [name:Dr. Daniel Brooks] on Tuesday.", "[name:Sarah Chen] will send the notes.", "Room 4B is free after lunch."],
    chips: ["Sarah Chen", "Emily Carter", "Daniel Brooks", "Megan Lee", "Jordan Diaz", "Jake Ross", "Dana Kim"] },
];
// chip placements in the 1440 x 900 design frame: x, y, rotation
const SPOTS = [[230, 150, -8], [1030, 165, 7], [150, 430, -5], [1095, 470, 9], [590, 650, -3]];
const CORNERS = [[-110, 330, -6], [1215, 610, 10]];
const FACT = { word: .40, shd: .30, win: .15, fruit: .55, corner: .75 };

const piiHTML = (s) => s.replace(/\[(\w+):([^\]]+)\]/g, (_, k, v) => `<span class="pii" data-k="${k}">${v}</span>`);

/* ------------------------------------------------------------------ pixel mosaic */
const root = getComputedStyle(document.documentElement);
const hex = (h) => { h = h.trim().replace("#", ""); return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)); };
const PAL = {};
["email", "card", "phone", "key", "id", "password", "name"].forEach((k) => { PAL[k] = { c: hex(root.getPropertyValue(`--${k}`)), i: hex(root.getPropertyValue(`--${k}-i`)) }; });
PAL.line = PAL.password;
const mix = (a, b, t) => a.map((v, j) => Math.round(v + (b[j] - v) * t));

function paint(el) {
  if (!el.dataset.t) el.dataset.t = el.textContent;
  let c = el.querySelector("canvas");
  if (!c) { c = document.createElement("canvas"); el.appendChild(c); }
  const r = el.getBoundingClientRect();
  // rect is in screen px; undo any ancestor scale so blocks track the font size
  const cs = getComputedStyle(el), fs = parseFloat(cs.fontSize) || 14;
  const scale = el.offsetWidth ? r.width / el.offsetWidth : 1;
  const w = Math.max(4, el.offsetWidth + 6), h = Math.max(4, el.offsetHeight * .88);
  const b = Math.max(3, fs / 3.3), cols = Math.max(2, Math.ceil(w / b)), rows = Math.max(2, Math.round(h / b));
  const off = document.createElement("canvas"); off.width = Math.ceil(w); off.height = Math.ceil(h);
  const o = off.getContext("2d", { willReadFrequently: true });
  o.font = `${cs.fontStyle} ${cs.fontWeight} ${fs}px ${cs.fontFamily}`; o.textBaseline = "middle"; o.fillStyle = "#000";
  o.fillText(el.dataset.t, 3, h / 2 + fs * .04);
  const d = o.getImageData(0, 0, off.width, off.height).data;
  c.width = cols; c.height = rows;
  const x = c.getContext("2d"), p = PAL[el.dataset.k] || PAL.password, dark = !!el.closest(".dark, .off-panel");
  for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
    let s = 0, n = 0;
    const x0 = Math.floor(i * off.width / cols), x1 = Math.floor((i + 1) * off.width / cols), y0 = Math.floor(j * off.height / rows), y1 = Math.floor((j + 1) * off.height / rows);
    for (let yy = y0; yy < y1; yy++) for (let xx = x0; xx < x1; xx++) { s += d[(yy * off.width + xx) * 4 + 3]; n++; }
    const cov = Math.min(1, (n ? s / n / 255 : 0) * 2.4), jit = (((i * 73 + j * 151) % 17) - 8) / 100;
    const t = Math.max(0, Math.min(1, (dark ? .2 + .55 * cov : .12 + .7 * cov) + jit));
    const col = dark ? mix(p.i, p.c, .35 + .65 * t) : mix(p.c, p.i, t);
    x.fillStyle = `rgb(${col})`; x.fillRect(i, j, 1, 1);
  }
  void scale;
}
const paintAll = (r = document) => $$(".pii", r).forEach(paint);

function sweep(win, dur = 1000) {
  const piis = $$(".pii", win), beam = $(".beam", win);
  piis.forEach((p) => p.classList.remove("on"));
  if (RM || !beam) { piis.forEach((p) => p.classList.add("on")); return; }
  const wr = win.getBoundingClientRect();
  beam.animate([{ opacity: 1, transform: "translateX(-100%)" }, { opacity: 1, transform: `translateX(${wr.width / (wr.width / win.offsetWidth || 1)}px)` }], { duration: dur, easing: "cubic-bezier(.45,0,.55,1)", fill: "forwards" })
    .finished.then(() => beam.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 220, fill: "forwards" }));
  piis.forEach((p) => { const f = (p.getBoundingClientRect().right - wr.left) / wr.width; setTimeout(() => p.classList.add("on"), Math.max(0, Math.min(.98, f)) * dur); });
}

/* ------------------------------------------------------------------ hero: build */
const hero = $(".hero"), stage = $("#stage"), tabs = $("#tabs"), uline = $("#uline");
const slides = KINDS.map((K, si) => {
  const s = document.createElement("section");
  s.className = `slide k-${K.k}`; s.setAttribute("aria-roledescription", "slide"); s.setAttribute("aria-label", `${si + 1} of ${KINDS.length}: ${K.tab}`);
  const chip = (v, [x, y, r], cls) => `<div class="fp ${cls}" style="left:calc(${x} * var(--u));top:calc(${y} * var(--u))"><span class="bob" style="--r:${r}deg;--bd:${(3.2 + Math.random() * 1.8).toFixed(2)}s;--bdl:${(-Math.random() * 4).toFixed(2)}s"><span class="mchip"><span class="pii on" data-k="${K.k}">${esc(v)}</span></span></span></div>`;
  s.innerHTML = `<div class="frame">
    <div class="layer l-word" aria-hidden="true"><p class="word">${K.word}</p></div>
    <div class="layer l-shd" aria-hidden="true">
      <i class="shd" style="left:calc(470*var(--u));top:calc(600*var(--u));width:calc(500*var(--u));height:calc(40*var(--u))"></i>
      <i class="shd" style="left:calc(170*var(--u));top:calc(520*var(--u));width:calc(200*var(--u));height:calc(22*var(--u))"></i>
      <i class="shd" style="left:calc(1110*var(--u));top:calc(560*var(--u));width:calc(190*var(--u));height:calc(22*var(--u))"></i>
    </div>
    <div class="layer l-win"><div class="win dark hwin" role="img" aria-label="${esc(K.title)} window, with ${esc(K.say)} pixelated">
      <div class="wt"><i></i><i></i><i></i><span>${esc(K.title)}</span><em class="live"><i></i>Hush</em></div>
      <div class="wb${K.mono ? " mono" : ""}">${K.lines.map((l) => `<p>${piiHTML(l)}</p>`).join("")}</div><i class="beam"></i>
    </div></div>
    <div class="layer l-fruit" aria-hidden="true">${SPOTS.map((sp, i) => chip(K.chips[i], sp, "")).join("")}</div>
    <div class="layer l-corner corner" aria-hidden="true">${CORNERS.map((sp, i) => chip(K.chips[5 + i], sp, "")).join("")}</div>
  </div>`;
  stage.appendChild(s);
  const b = document.createElement("button");
  b.className = "tab"; b.type = "button"; b.setAttribute("role", "tab"); b.textContent = K.tab;
  b.addEventListener("click", () => { touch(); go(si, si > cur ? 1 : -1); });
  tabs.insertBefore(b, uline);
  return s;
});
const tabBtns = $$(".tab", tabs);
const layers = (s) => ({ word: $(".l-word", s), shd: $(".l-shd", s), win: $(".l-win", s), fruit: $(".l-fruit", s), corner: $(".l-corner", s) });

let cur = 0, busy = false, U = 1, FW = 1440;
function mobile() { return innerWidth <= 820 || innerHeight > innerWidth; }
function layout() {
  const W = innerWidth, H = hero.clientHeight || innerHeight, m = mobile();
  U = m ? Math.min(W / 580, (H - 300) / 520) : Math.min(W / 1440, H / 900);
  FW = 1440 * U;
  const n = m ? 1 : Math.max(.5, Math.min(1.3, Math.min(W / 1440, H / 900)));
  document.documentElement.style.setProperty("--u", U + "px");
  document.documentElement.style.setProperty("--n", n + "px");
  // mobile: centre the window between the tabs (top ~90px) and the pitch (bottom ~250px)
  const fy = m ? ((90 + (H - 250)) / 2 - H / 2) - (385 - 450) * U : 0;
  hero.style.setProperty("--fy", fy + "px");
  const vis = m ? Math.min(1440, W / U) * .96 : 1340;
  $$(".word", stage).forEach((w) => {
    w.style.fontSize = "100px";
    const w100 = w.offsetWidth || 1;
    const F = Math.min(400, vis / w100 * 100);
    w.style.fontSize = F * U + "px";
    w.style.top = ((m ? 125 : 380) - .5 * F) * U + "px";
  });
  moveLine();
}
function moveLine() {
  const t = tabBtns[cur]; if (!t) return;
  uline.style.width = t.offsetWidth + "px"; uline.style.transform = `translateX(${t.offsetLeft}px)`;
  if (mobile()) tabs.scrollTo({ left: t.offsetLeft - 18, behavior: RM ? "auto" : "smooth" });
}
function setCaption(i) {
  tabBtns.forEach((b, j) => b.setAttribute("aria-selected", String(j === i)));
  $("#count").textContent = `${String(i + 1).padStart(2, "0")} / ${String(KINDS.length).padStart(2, "0")}`;
  const hw = $("#hword");
  if (RM) { hw.textContent = KINDS[i].say; }
  else hw.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(-.3em)" }], { duration: 220, easing: "ease-in", fill: "forwards" }).finished.then(() => {
    hw.textContent = KINDS[i].say;
    hw.animate([{ opacity: 0, transform: "translateY(.3em)" }, { opacity: 1, transform: "none" }], { duration: 380, easing: "cubic-bezier(.2,.8,.2,1)", fill: "forwards" });
  });
  hero.style.background = getComputedStyle(slides[i]).backgroundColor;
}

/* ------------------------------------------------------------------ hero: the measured wipe */
const COV = [[0, 0], [.031, .006], [.134, .012], [.206, .023], [.278, .047], [.34, .07], [.412, .105], [.485, .158], [.546, .246], [.583, .55], [.62, .825], [.69, .9], [.79, .94], [.85, .956], [.93, .975], [1, 1]];
function cover(t) {
  if (t <= 0) return 0; if (t >= 1) return 1;
  for (let i = 1; i < COV.length; i++) if (t <= COV[i][0]) {
    const [t0, c0] = COV[i - 1], [t1, c1] = COV[i], k = (t - t0) / (t1 - t0);
    return c0 + (c1 - c0) * (3 * k * k - 2 * k * k * k);
  }
  return 1;
}
function go(n, dir) {
  if (busy || n === cur) return;
  const A = slides[cur], B = slides[n], LA = layers(A), LB = layers(B);
  busy = true; cur = n; setCaption(n); moveLine();
  $$(".hwin .pii", B).forEach((p) => p.classList.remove("on"));
  const done = () => {
    [A, B].forEach((s) => { s.style.clipPath = ""; s.style.zIndex = ""; Object.values(layers(s)).forEach((l) => l.style.transform = ""); });
    A.classList.remove("cur"); A.style.visibility = ""; B.classList.add("cur"); B.style.visibility = "";
    busy = false; sweep($(".hwin", B), 950);
  };
  B.style.visibility = "visible"; B.style.zIndex = 1; A.style.zIndex = 2;
  if (RM) return done();
  const t0 = performance.now();
  const step = (now) => {
    const t = (now - t0) / 970, c = cover(Math.min(1, t));
    A.style.clipPath = dir > 0 ? `inset(0 ${c * 100}% 0 0)` : `inset(0 0 0 ${c * 100}%)`;
    Object.values(LA).forEach((l) => l.style.transform = `translateX(${-dir * c * .14 * FW}px)`);
    const kk = Math.max(0, Math.min(1, (t - .5) / .42)), k = 1 - (1 - kk) * (1 - kk);
    for (const key in LB) LB[key].style.transform = `translateX(${dir * (1 - k) * FACT[key] * FW}px)`;
    if (t >= 1 && k >= 1) done(); else requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
const next = () => go((cur + 1) % KINDS.length, 1);
const prev = () => go((cur - 1 + KINDS.length) % KINDS.length, -1);
let lastTouch = 0;
const touch = () => { lastTouch = Date.now(); };
$("#next").addEventListener("click", () => { touch(); next(); });
$("#prev").addEventListener("click", () => { touch(); prev(); });
let heroVisible = true;
new IntersectionObserver(([e]) => { heroVisible = e.isIntersecting && e.intersectionRatio > .4; }, { threshold: [0, .4, .8] }).observe(hero);
addEventListener("keydown", (e) => {
  if (!heroVisible || e.target.closest("input, textarea, .menu, .edit")) return;
  if (e.key === "ArrowRight") { touch(); next(); } else if (e.key === "ArrowLeft") { touch(); prev(); }
});
let px = null, py = null;
hero.addEventListener("pointerdown", (e) => { if (e.target.closest("a, button")) return; px = e.clientX; py = e.clientY; });
addEventListener("pointerup", (e) => {
  if (px == null) return; const dx = e.clientX - px, dy = e.clientY - py; px = null;
  if (Math.abs(dx) > 45 && Math.abs(dx) > Math.abs(dy)) { touch(); dx < 0 ? next() : prev(); }
});
setInterval(() => { if (heroVisible && !document.hidden && Date.now() - lastTouch > 8000) next(); }, 4200);

/* ------------------------------------------------------------------ hero: opening */
function opening() {
  slides[0].classList.add("cur"); setCaption(0);
  const ui = [$(".hrow .logo"), tabs, $(".hdl"), $(".pitch"), $(".cta"), $(".arrows")];
  if (RM) { $$(".hwin .pii", slides[0]).forEach((p) => p.classList.add("on")); return; }
  ui.forEach((el) => el.classList.add("pre"));
  const L = layers(slides[0]), ease = "cubic-bezier(.22,.8,.3,1)";
  for (const key in L) L[key].animate([{ transform: `translateX(${FACT[key] * FW}px)` }, { transform: "none" }], { duration: 900, easing: ease });
  ui.forEach((el, i) => el.animate([{ opacity: 0, translate: "0 14px" }, { opacity: 1, translate: "0 0" }], { duration: 1000, delay: 250 + i * 80, easing: ease, fill: "backwards" }).finished.then(() => el.classList.remove("pre")));
  setTimeout(() => ui.forEach((el) => el.classList.remove("pre")), 3000);
  setTimeout(() => sweep($(".hwin", slides[0]), 1000), 950);
}

/* ------------------------------------------------------------------ sticky bar + reveals */
const bar = $("#bar");
const onScroll = () => bar.classList.toggle("show", scrollY > hero.offsetHeight - 90);
addEventListener("scroll", onScroll, { passive: true });
const io = new IntersectionObserver((es) => es.forEach((e) => {
  if (!e.isIntersecting) return;
  e.target.classList.add("in"); io.unobserve(e.target);
  $$(".win.sweep", e.target).forEach((w) => setTimeout(() => sweep(w, 1100), RM ? 0 : 450));
  if (e.target.classList.contains("intro-line")) $$(".pii", e.target).forEach((p, i) => setTimeout(() => p.classList.add("on"), RM ? 0 : 500 + i * 260));
}), { threshold: .2, rootMargin: "0px 0px -8% 0px" });
$$(".rv").forEach((el) => io.observe(el));

/* ------------------------------------------------------------------ what it hides */
const picks = $$("#picks input"), hidCount = $("#hidCount");
function countHidden() { hidCount.textContent = $$("#scanRows .pii").filter((p) => !document.body.classList.contains(`off-${p.dataset.k}`)).length; }
picks.forEach((inp) => inp.addEventListener("change", () => { document.body.classList.toggle(`off-${inp.dataset.k}`, !inp.checked); countHidden(); }));
$$("#scanRows .pii").forEach((p) => p.classList.add("on"));

/* ------------------------------------------------------------------ switches */
$("#wifiTg").addEventListener("click", (e) => { const b = e.currentTarget, on = b.getAttribute("aria-checked") !== "true"; b.setAttribute("aria-checked", on); $("#wifiSub").textContent = on ? "On · Hush still never sends your screen" : "Off"; });
$("#offlineSw").addEventListener("click", (e) => { const b = e.currentTarget; b.setAttribute("aria-checked", String(b.getAttribute("aria-checked") !== "true")); });

/* ------------------------------------------------------------------ fixing a miss */
const MAIL = [
  { t: "Invoice 2291 is overdue", v: null, subj: true },
  { t: "From: Billing <accounts@acme-payroll.co>", v: "accounts@acme-payroll.co", k: "email" },
  { t: "Your card ending 4242 was declined.", v: null },
  { t: "Card on file: 4111 1111 1111 1111", v: "4111 1111 1111 1111", k: "card" },
  { t: "Questions? Call (212) 555-0199", v: "(212) 555-0199", k: "phone" },
  { t: "Project Blue Heron invoices move to Q1.", v: null },
];
let rules = [], once = {};
const say = { value: "Value hidden from the call", line: "Whole line hidden from the call", none: "Visible to the call" };
function state(i) {
  const m = MAIL[i];
  if (once[i] === "hide") return "line";
  if (once[i] === "show") return "none";
  const r = rules.find((r) => r.text === m.t);
  if (r) return r.kind === "hide_line" ? "line" : "none";
  return m.v ? "value" : "none";
}
function callLine(m, st) {
  const cls = `ln${m.subj ? " subj" : ""}`;
  if (st === "line") return `<p class="${cls}"><span class="pii on" data-k="line">${esc(m.t)}</span></p>`;
  if (st === "value") { const k = m.t.indexOf(m.v); return `<p class="${cls}">${esc(m.t.slice(0, k))}<span class="pii on" data-k="${m.k}">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`; }
  return `<p class="${cls}">${esc(m.t)}</p>`;
}
const editLines = $("#editLines"), editThem = $("#editThem"), rulesLine = $("#rulesLine");
function renderEdit(flash = -1) {
  editLines.innerHTML = MAIL.map((m, i) => { const st = state(i); return `<button type="button" class="ln${m.subj ? " subj" : ""}${st !== "none" ? " has" : ""}" data-i="${i}" aria-haspopup="menu">${esc(m.t)}<span class="st">${say[st]}</span></button>`; }).join("");
  editThem.innerHTML = MAIL.map((m, i) => callLine(m, state(i))).join("");
  paintAll(editThem);
  if (flash >= 0) editThem.children[flash]?.classList.add("flash");
  rulesLine.innerHTML = rules.length ? rules.map((r) => `${r.kind === "hide_line" ? "Always hide" : "Always show"} <b>“${esc(r.text)}”</b>`).join("<br>") : "No rules yet.";
}
const menu = $("#menu"); let menuFor = -1, menuY = 0;
function openMenu(i, x, y) {
  menuFor = i; menuY = scrollY; $("#menuHead").textContent = MAIL[i].t; menu.hidden = false;
  const r = menu.getBoundingClientRect();
  menu.style.left = Math.min(x, innerWidth - r.width - 8) + "px"; menu.style.top = Math.min(y, innerHeight - r.height - 8) + "px";
  $("button", menu).focus({ preventScroll: true });
}
function closeMenu(refocus) { if (menu.hidden) return; menu.hidden = true; if (refocus) $(`[data-i="${menuFor}"]`, editLines)?.focus({ preventScroll: true }); }
const lineOf = (e) => e.target.closest(".ln");
editLines.addEventListener("click", (e) => { const l = lineOf(e); if (!l) return; const r = l.getBoundingClientRect(); openMenu(+l.dataset.i, e.detail ? e.clientX : r.left + 20, e.detail ? e.clientY : r.bottom); });
editLines.addEventListener("contextmenu", (e) => { const l = lineOf(e); if (l) { e.preventDefault(); openMenu(+l.dataset.i, e.clientX, e.clientY); } });
menu.addEventListener("click", (e) => {
  const b = e.target.closest("button[data-a]"); if (!b) return;
  const a = b.dataset.a, i = menuFor, text = MAIL[i].t;
  if (a === "hide" || a === "show") once[i] = a;
  else if (a === "reset") { delete once[i]; rules = rules.filter((r) => r.text !== text); }
  else { delete once[i]; rules = rules.filter((r) => r.text !== text).concat({ kind: a, text }); }
  closeMenu(false); renderEdit(i); $(`[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
});
menu.addEventListener("keydown", (e) => {
  const list = $$("button", menu), k = list.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); list[(k + 1) % list.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); list[(k - 1 + list.length) % list.length].focus(); }
  if (e.key === "Tab") closeMenu(false);
});
addEventListener("keydown", (e) => { if (e.key === "Escape") closeMenu(true); });
addEventListener("pointerdown", (e) => { if (!menu.hidden && !e.target.closest(".menu, .ln")) closeMenu(false); });
addEventListener("scroll", () => { if (Math.abs(scrollY - menuY) > 80) closeMenu(false); }, { passive: true });

/* ------------------------------------------------------------------ boot */
document.fonts.ready.then(() => {
  layout(); renderEdit(); paintAll(); countHidden(); opening(); onScroll();
});
let rt; addEventListener("resize", () => { clearTimeout(rt); rt = setTimeout(() => { layout(); paintAll(); }, 150); });
})();
