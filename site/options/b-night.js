(() => {
  document.documentElement.classList.add("js");
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const RM = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const root = getComputedStyle(document.documentElement);
  const KC = {};
  ["email", "card", "phone", "key", "id", "password", "name"].forEach((k) => {
    const h = root.getPropertyValue("--k-" + k).trim().replace("#", "");
    KC[k] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
  });

  // ------------------------------------------------ mosaic: real blocky pixelation of the value's own text
  const PAD = 3;
  function wrap(c, text, max) {
    const out = []; let line = "";
    for (const w of text.split(/\s+/)) { const t = line ? line + " " + w : w; if (c.measureText(t).width > max && line) { out.push(line); line = w; } else line = t; }
    return out.concat(line);
  }
  function mosaic(el) {
    el.querySelector(":scope > canvas.mz")?.remove();
    const w = el.offsetWidth, h = el.offsetHeight;
    if (!w || !h) return;
    const cs = getComputedStyle(el), fs = parseFloat(cs.fontSize);
    const W = w + PAD * 2, H = h + PAD * 2, B = Math.max(4, Math.round(fs * 0.34));
    const off = document.createElement("canvas"); off.width = W; off.height = H;
    const c = off.getContext("2d", { willReadFrequently: true });
    c.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    c.fillStyle = "#fff"; c.textBaseline = "middle";
    const lh = parseFloat(cs.lineHeight) || fs * 1.4, text = el.textContent.trim();
    const lines = h > lh * 1.5 ? wrap(c, text, w + 1) : [text];
    lines.forEach((t, i) => c.fillText(t, PAD, PAD + (lines.length > 1 ? lh * (i + .5) : h / 2)));
    const src = c.getImageData(0, 0, W, H).data;
    const cols = Math.ceil(W / B), rows = Math.ceil(H / B);
    const out = document.createElement("canvas"); out.width = cols; out.height = rows; out.className = "mz";
    const o = out.getContext("2d"), img = o.createImageData(cols, rows);
    const [r, g, b] = KC[el.dataset.k] || KC.password;
    for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
      let a = 0, n = 0;
      for (let yy = y * B; yy < Math.min(H, (y + 1) * B); yy++) for (let xx = x * B; xx < Math.min(W, (x + 1) * B); xx++) { a += src[(yy * W + xx) * 4 + 3]; n++; }
      const cov = n ? a / n / 255 : 0, j = .8 + ((x * 37 + y * 61) % 23) / 75, i = (y * cols + x) * 4;
      img.data[i] = Math.min(255, r * j); img.data[i + 1] = Math.min(255, g * j); img.data[i + 2] = Math.min(255, b * j);
      img.data[i + 3] = 255 * (.2 + .8 * Math.min(1, cov * 2.6));
    }
    o.putImageData(img, 0, 0);
    out.style.width = cols * B + "px"; out.style.height = rows * B + "px";
    el.appendChild(out);
  }
  const mosaicAll = (r = document) => $$(".redact .pii", r).forEach(mosaic);

  // ------------------------------------------------ hero word
  const s = $(".secret"), sc = s.querySelector("canvas"), st = s.querySelector(".t");
  function paintSecret() {
    const r = sc.getBoundingClientRect(), dpr = devicePixelRatio || 1;
    if (!r.width) return;
    const fs = parseFloat(getComputedStyle(st).fontSize), block = Math.max(6, Math.round(fs / 7));
    const w = Math.ceil(r.width / block), h = Math.ceil(r.height / block);
    const off = document.createElement("canvas"); off.width = Math.ceil(r.width); off.height = Math.ceil(r.height);
    const o = off.getContext("2d", { willReadFrequently: true });
    o.font = `italic 400 ${fs}px "Instrument Serif"`; o.fillStyle = "#fff"; o.fillText("secrets", fs * .06, r.height * .72);
    const img = o.getImageData(0, 0, off.width, off.height).data;
    sc.width = Math.ceil(r.width * dpr); sc.height = Math.ceil(r.height * dpr);
    const x = sc.getContext("2d"), bx = sc.width / w, by = sc.height / h, hues = [330, 300, 262, 230, 170];
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
      let sum = 0, n = 0;
      for (let yy = j * block; yy < Math.min(off.height, (j + 1) * block); yy += 2) for (let xx = i * block; xx < Math.min(off.width, (i + 1) * block); xx += 2) { sum += img[(yy * off.width + xx) * 4 + 3]; n++; }
      const cov = n ? sum / n / 255 : 0, hu = hues[Math.min(hues.length - 1, Math.floor(i / w * hues.length))];
      x.fillStyle = `hsla(${hu}, 70%, ${70 + ((i * 37 + j * 61) % 14)}%, ${.28 + .72 * Math.min(1, cov * 2.2)})`;
      x.fillRect(Math.floor(i * bx), Math.floor(j * by), Math.ceil(bx), Math.ceil(by));
    }
  }
  const show = () => s.classList.remove("hid"), hide = () => s.classList.add("hid");
  s.addEventListener("pointerenter", show); s.addEventListener("pointerleave", hide);
  s.addEventListener("focus", show); s.addEventListener("blur", hide);

  // ------------------------------------------------ story: two screens
  const mail = $("[data-mail]"), copy = $("[data-mail-copy]");
  copy.innerHTML = mail.innerHTML;
  const PINGS = [
    ["D", "#c9def5", "Dana", "new number is", "(212) 555-0199", "phone"],
    ["J", "#f3c6d8", "Jake", "send it to", "jake.m@northwind.io", "email"],
    ["S", "#c5e9d6", "Sarah", "card for the refund:", "4111 1111 1111 1111", "card"],
  ];
  let pi = 0;
  $("#ping").addEventListener("click", () => {
    const [a, c, who, txt, v, k] = PINGS[pi++ % PINGS.length];
    const html = `<div class="toast"><span class="av" style="background:${c}">${a}</span><b>${who}</b><span>${txt} <span class="pii" data-k="${k}">${v}</span></span></div>`;
    [mail, copy].forEach((w) => { const t = $(".toasts", w); t.insertAdjacentHTML("beforeend", html); while (t.children.length > 2) t.firstElementChild.remove(); });
    requestAnimationFrame(() => $$(".toasts .pii", copy).forEach(mosaic));
  });
  $("#pause").addEventListener("click", (e) => {
    const b = e.currentTarget, on = b.getAttribute("aria-pressed") !== "true";
    b.setAttribute("aria-pressed", on); b.querySelector("span").textContent = on ? "Resume Hush" : "Pause Hush";
    $(".paused", copy.parentElement).hidden = !on;
  });

  // ------------------------------------------------ feature cards: beam sweep
  function sweep(win) {
    const r = win.getBoundingClientRect();
    win.style.setProperty("--w", r.width + "px");
    $$(".pii", win).forEach((p) => { const pr = p.getBoundingClientRect(); p.style.setProperty("--t", (RM ? 0 : Math.max(0, (pr.right - r.left) / r.width) * 1.1) + "s"); });
    win.classList.add("run", "swept");
  }

  // ------------------------------------------------ scanner + kind toggles
  const tpl = $("#rows").innerHTML;
  $$(".scanner .track").forEach((t) => { t.innerHTML = tpl + tpl; });
  $("#picks").addEventListener("change", (e) => {
    const k = e.target.dataset.k; if (k) document.body.classList.toggle("off-" + k, !e.target.checked);
  });

  // ------------------------------------------------ edit mode demo
  const MAIL = [
    { t: "Invoice 2291 is overdue", v: null, subj: true },
    { t: "From: Billing <accounts@acme-payroll.co>", v: "accounts@acme-payroll.co", k: "email" },
    { t: "Your card ending 4242 was declined.", v: null },
    { t: "Card on file: 4111 1111 1111 1111", v: "4111 1111 1111 1111", k: "card" },
    { t: "Questions? Call (212) 555-0199", v: "(212) 555-0199", k: "phone" },
    { t: "Project Blue Heron invoices move to Q1.", v: null },
  ];
  let rules = [], once = {};
  const state = (i) => {
    const m = MAIL[i];
    if (once[i]) return once[i] === "hide" ? "line" : "none";
    const r = rules.find((r) => r.text === m.t);
    if (r) return r.kind === "hide_line" ? "line" : "none";
    return m.v ? "value" : "none";
  };
  const esc = (x) => x.replace(/&/g, "&amp;").replace(/</g, "&lt;");
  const lineHTML = (m, s2) => {
    const cls = `ln${m.subj ? " subj" : ""}${s2 === "line" ? " whole" : ""}`;
    if (s2 === "line") return `<p class="${cls}"><span class="pii" data-k="password">${esc(m.t)}</span></p>`;
    if (s2 === "value") { const k = m.t.indexOf(m.v); return `<p class="${cls}">${esc(m.t.slice(0, k))}<span class="pii v" data-k="${m.k}">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`; }
    return `<p class="${cls}">${esc(m.t)}</p>`;
  };
  const editLines = $("#editLines"), editThem = $("#editThem"), rulesLine = $("#rulesLine"), ctx = $("#ctx");
  const say = { value: "Value hidden from the call", line: "Whole line hidden from the call", none: "Visible to the call" };
  function renderEdit(flash = -1) {
    const html = MAIL.map((m, i) => lineHTML(m, state(i))).join("");
    editLines.innerHTML = html; editThem.innerHTML = html;
    $$(".ln", editLines).forEach((l, i) => {
      l.dataset.i = i; l.tabIndex = 0; l.setAttribute("role", "button"); l.setAttribute("aria-haspopup", "menu");
      l.setAttribute("aria-label", `${MAIL[i].t}. ${say[state(i)]}. Open menu.`);
      if (i === flash && !RM) l.animate([{ transform: "scale(1.03)" }, { transform: "none" }], { duration: 300, easing: "ease-out" });
      $$(".pii", l).forEach((p) => p.classList.remove("pii"));
    });
    mosaicAll(editThem);
    rulesLine.innerHTML = rules.length ? rules.map((r) => `${r.kind === "hide_line" ? "Always hide" : "Always show"} <b>“${esc(r.text)}”</b>`).join("<br>") : "No rules yet.";
  }
  let ctxFor = -1;
  function openMenu(i, x, y) {
    ctxFor = i;
    const s2 = state(i), m = MAIL[i], r = rules.find((r) => r.text === m.t);
    const acts = [[s2 === "none" ? "Hide this once" : "Show this once", "once"]];
    if (r?.kind !== "hide_line") acts.push(["Always hide this line", "hide_line"]);
    if (r?.kind !== "show_line") acts.push(["Always show this line", "show_line"]);
    ctx.innerHTML = `<p>${say[s2]}</p>` + acts.map(([l, a]) => `<button type="button" role="menuitem" data-a="${a}">${l}</button>`).join("");
    ctx.hidden = false;
    const b = ctx.getBoundingClientRect();
    ctx.style.left = Math.max(8, Math.min(x, innerWidth - b.width - 8)) + "px";
    ctx.style.top = Math.max(8, Math.min(y, innerHeight - b.height - 8)) + "px";
    $("button", ctx).focus({ preventScroll: true });
  }
  const closeCtx = () => { ctx.hidden = true; };
  ctx.addEventListener("click", (e) => {
    const a = e.target.closest("button")?.dataset.a; if (!a) return;
    const i = ctxFor, text = MAIL[i].t;
    if (a === "once") once[i] = state(i) === "none" ? "hide" : "show";
    else { delete once[i]; rules = rules.filter((r) => r.text !== text).concat({ kind: a, text }); }
    closeCtx(); renderEdit(i); $(`[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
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
    const l = lineOf(e); if (!l || !["Enter", " ", "ContextMenu"].includes(e.key)) return;
    e.preventDefault(); const r = l.getBoundingClientRect(); openMenu(+l.dataset.i, r.left + 12, r.bottom + 4);
  });
  document.addEventListener("pointerdown", (e) => { if (!ctx.hidden && !ctx.contains(e.target) && !lineOf(e)) closeCtx(); });
  addEventListener("scroll", closeCtx, { passive: true });
  document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.altKey && e.code === "KeyR") { e.preventDefault(); $("#fix").scrollIntoView({ behavior: RM ? "auto" : "smooth" }); setTimeout(() => $(".ln", editLines)?.focus({ preventScroll: true }), RM ? 0 : 700); }
    if (e.key === "Escape" && !ctx.hidden) { closeCtx(); $(`[data-i="${ctxFor}"]`, editLines)?.focus(); }
  });

  // ------------------------------------------------ switches
  const osw = $("#offlineSw"), otx = $("#offlineTxt");
  osw.addEventListener("click", () => {
    const on = osw.getAttribute("aria-checked") !== "true"; osw.setAttribute("aria-checked", on);
    otx.innerHTML = on ? "Hush goes online only to download a model, when you click Download. With <i>Never go online</i> on, it won’t connect at all."
      : "Hush can now download a model when you click Download. Nothing else ever goes online, and your screen never does.";
  });
  const wsw = $("#wifiSw"), wsub = $("#wifiSub");
  wsw.addEventListener("click", () => { const on = wsw.getAttribute("aria-checked") !== "true"; wsw.setAttribute("aria-checked", on); wsub.textContent = on ? "On · Hush still sends nothing" : "Off"; });

  // ------------------------------------------------ top bar + active link
  const top = $("#top");
  const onScroll = () => top.classList.toggle("scrolled", scrollY > 40);
  addEventListener("scroll", onScroll, { passive: true }); onScroll();
  const links = $$(".nav a");
  const sio = new IntersectionObserver((es) => es.forEach((e) => {
    if (!e.isIntersecting) return;
    links.forEach((a) => a.classList.toggle("on", a.getAttribute("href") === "#" + e.target.id));
  }), { rootMargin: "-45% 0px -50% 0px" });
  ["hides", "offline", "fix", "setup", "faq"].forEach((id) => sio.observe(document.getElementById(id)));

  // ------------------------------------------------ reveals, sweeps, lazy video
  const io = new IntersectionObserver((es) => es.forEach((e) => {
    if (!e.isIntersecting) return;
    const el = e.target; io.unobserve(el);
    const sib = [...el.parentElement.children].filter((c) => c.classList.contains("rv"));
    el.style.setProperty("--rd", Math.min(4, sib.indexOf(el)) * .08 + "s");
    el.classList.add("in");
    const w = el.querySelector(".sweep"); if (w) setTimeout(() => sweep(w), RM ? 0 : 450);
  }), { threshold: .18 });
  $$(".rv").forEach((el) => io.observe(el));
  const vio = new IntersectionObserver((es) => es.forEach((e) => {
    const v = e.target;
    if (e.isIntersecting) { if (!v.src) v.src = v.dataset.src; if (!RM) v.play().catch(() => {}); } else if (v.src) v.pause();
  }), { rootMargin: "300px 0px" });
  $$("video[data-src]").forEach((v) => vio.observe(v));
  if (RM) $$("video").forEach((v) => { v.removeAttribute("autoplay"); v.pause(); });

  // ------------------------------------------------ boot
  renderEdit();
  document.fonts.ready.then(() => {
    mosaicAll(); renderEdit(); paintSecret();
    setTimeout(hide, RM ? 0 : 1900);
  });
  let rt; addEventListener("resize", () => { clearTimeout(rt); rt = setTimeout(() => { mosaicAll(); paintSecret(); }, 150); });
})();
