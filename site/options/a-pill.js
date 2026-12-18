// Hush · option A (pill). No dependencies.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const RM = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  const phone = () => innerWidth <= 720;

  // ---------------------------------------------------------------- flowing white lines
  let d = "";
  for (let i = 0; i < 15; i++) {
    const y = 120 + i * 52, a = 60 + (i % 4) * 30, w = (1.2 + (i * 7 % 28) / 10).toFixed(1), o = (.55 + (i * 13 % 30) / 100).toFixed(2);
    d += `<path stroke-width="${w}" opacity="${o}" d="M-40 ${y + 260} C 380 ${y + 260 - a}, 520 ${y - 40 + a}, 900 ${y - 120} S 1300 ${y - 330}, 1500 ${y - 380}"/>`;
  }
  $("#lines").innerHTML = d;

  // ---------------------------------------------------------------- mosaic
  // Draw the value's text into a canvas, average it into blocks, show the blocks scaled up.
  const PAD = 3, SUN = [[226, 132, 166], [150, 124, 222], [100, 184, 152]];
  const rgb = (css) => (css.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number);
  function bgOf(el) {
    for (let n = el; n; n = n.parentElement) {
      const c = getComputedStyle(n).backgroundColor;
      if (c && c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
    }
    return "rgb(255,255,255)";
  }
  function mosaic(el) {
    el.querySelector(":scope > canvas.mz")?.remove();
    const rects = el.getClientRects();
    if (!rects.length) return;
    const w = el.offsetWidth || rects[0].width, h = el.offsetHeight || rects[0].height;
    if (!w || !h) return;
    const cs = getComputedStyle(el), fs = parseFloat(cs.fontSize);
    const clear = el.classList.contains("hw");
    const BLOCK = clear ? Math.max(5, Math.round(fs * .32)) : Math.max(6, Math.round(fs * .34));
    const W = Math.ceil(w + PAD * 2), H = Math.ceil(clear ? fs * 1.2 : h + PAD * 2);
    const top = clear ? (h - H) / 2 : -PAD;
    const full = document.createElement("canvas"); full.width = W; full.height = H;
    const c = full.getContext("2d", { willReadFrequently: true });
    const bg = bgOf(el.parentElement || el);
    if (!clear) { c.fillStyle = bg; c.fillRect(0, 0, W, H); }
    c.fillStyle = cs.color;
    c.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    c.textBaseline = "middle";
    c.fillText(el.textContent.trim().replace(/\s+/g, " "), PAD, H * .52);
    const cw = Math.ceil(W / BLOCK), ch = Math.ceil(H / BLOCK);
    const src = c.getImageData(0, 0, W, H).data;
    const out = document.createElement("canvas"); out.width = cw; out.height = ch;
    const o = out.getContext("2d"), img = o.createImageData(cw, ch);
    const [br, bgg, bb] = rgb(bg);
    for (let by = 0; by < ch; by++) for (let bx = 0; bx < cw; bx++) {
      let r = 0, g = 0, b = 0, a = 0, n = 0;
      for (let y = by * BLOCK; y < Math.min(H, (by + 1) * BLOCK); y++) for (let x = bx * BLOCK; x < Math.min(W, (bx + 1) * BLOCK); x++) {
        const i = (y * W + x) * 4; r += src[i]; g += src[i + 1]; b += src[i + 2]; a += src[i + 3]; n++;
      }
      const j = (by * cw + bx) * 4;
      if (clear) {
        const u = clamp(bx / cw + (((bx * 7 + by * 13) % 5) - 2) * .035);
        const [p0, p1] = u < .5 ? [SUN[0], SUN[1]] : [SUN[1], SUN[2]], f = u < .5 ? u * 2 : u * 2 - 1;
        img.data[j] = p0[0] + (p1[0] - p0[0]) * f; img.data[j + 1] = p0[1] + (p1[1] - p0[1]) * f; img.data[j + 2] = p0[2] + (p1[2] - p0[2]) * f;
        img.data[j + 3] = clamp((a / n) / 255 * 2.4 + (a > 0 ? .2 : 0)) * 255;
        continue;
      }
      const k = 2.4;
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
  const mosaicAll = (root = document) => $$(".redact .pii, .chipx .pii", root).forEach(mosaic);

  // ---------------------------------------------------------------- build pixelated twins
  const mailYou = $(".layer-you"), mailCall = $(".layer-call");
  mailCall.innerHTML = mailYou.innerHTML;
  $$(".pane").forEach((p) => {
    const t = $(".win", p).cloneNode(true);
    t.classList.add("twin", "redact"); t.setAttribute("aria-hidden", "true");
    p.insertBefore(t, $(".beam", p));
  });

  // scanner rows
  const ROWS = [
    ["email", "#e884a6", "Email", "Reply to <span class=pii data-k=email>maya.r@northwind.io</span>"],
    ["card", "#f0a35e", "Card", "Card on file <span class=pii data-k=card>4111 1111 1111 1111</span>"],
    [null, "", "Left alone", "Invoice 2291 is overdue"],
    ["key", "#8fcf6a", "API key", "STRIPE_KEY=<span class=pii data-k=key>sk_live_51HfQ2Kx9</span>"],
    ["phone", "#e3c447", "Phone", "Call me on <span class=pii data-k=phone>(212) 555-0199</span>"],
    ["id", "#5cc3d6", "SSN", "SSN <span class=pii data-k=id>078-05-1120</span>"],
    ["id", "#5cc3d6", "DOB", "DOB: <span class=pii data-k=id>04/12/1988</span>"],
    ["id", "#5cc3d6", "MRN", "MRN: <span class=pii data-k=id>00482113</span>"],
    ["password", "#a68cf0", "Password", "password: <span class=pii data-k=password>Tr0ub4dor&amp;3</span>"],
    ["name", "#7b8cff", "Name", "Patient: <span class=pii data-k=name>Emily Carter</span>"],
    [null, "", "Left alone", "Standup moved to 4:30"],
  ];
  $("#scanTable").insertAdjacentHTML("beforeend", ROWS.map(([k, c, l, h]) =>
    `<div class="tr${k ? "" : " ok"}" style="--c:${c}"><span class="k"><i></i>${l}</span><span class="you">${h.replace(/class=pii/g, "")}</span><span class="call redact">${h}</span></div>`).join(""));

  $$("#picks input").forEach((i) => i.addEventListener("change", () => {
    document.body.classList.toggle("off-" + i.dataset.k, !i.checked);
  }));

  // ---------------------------------------------------------------- compare slider
  const cmp = $("#cmp"), range = $("#cmpRange");
  range.addEventListener("input", () => cmp.style.setProperty("--x", range.value + "%"));

  // ---------------------------------------------------------------- offline switch
  const sw = $("#offlineSw");
  sw.addEventListener("click", () => sw.setAttribute("aria-checked", sw.getAttribute("aria-checked") === "true" ? "false" : "true"));

  // ---------------------------------------------------------------- edit mode demo
  const MAIL = [
    { t: "Invoice 2291 is overdue", v: null, subj: true },
    { t: "From: Billing <accounts@acme-payroll.co>", v: "accounts@acme-payroll.co" },
    { t: "Your card ending 4242 was declined.", v: null },
    { t: "Card on file: 4111 1111 1111 1111", v: "4111 1111 1111 1111" },
    { t: "Questions? Call (212) 555-0199", v: "(212) 555-0199" },
    { t: "Project Blue Heron invoices move to Q1.", v: null },
  ];
  let rules = [], once = {};
  const state = (i) => {
    const m = MAIL[i];
    if (once[i] === "hide") return "line";
    if (once[i] === "show") return "none";
    const r = rules.find((r) => r.text === m.t);
    if (r) return r.kind === "hide_line" ? "line" : "none";
    return m.v ? "value" : "none";
  };
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
  const say = { value: "Value hidden from the call", line: "Whole line hidden from the call", none: "Visible to the call" };
  function lineHTML(m, st, them) {
    const cls = `ln${m.subj ? " subj" : ""} st-${st}`;
    const p = them ? "pii" : "v";
    if (st === "line") return `<p class="${cls}"><span class="${p}">${esc(m.t)}</span></p>`;
    if (st === "value") { const k = m.t.indexOf(m.v); return `<p class="${cls}">${esc(m.t.slice(0, k))}<span class="${p}">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`; }
    return `<p class="${cls}">${esc(m.t)}</p>`;
  }
  const editLines = $("#editLines"), editThem = $("#editThem"), rulesLine = $("#rulesLine"), ctx = $("#ctx");
  function renderEdit(flash = -1) {
    editLines.innerHTML = MAIL.map((m, i) => lineHTML(m, state(i), false)).join("");
    editThem.innerHTML = MAIL.map((m, i) => lineHTML(m, state(i), true)).join("");
    $$(".ln", editLines).forEach((l, i) => {
      Object.assign(l, { tabIndex: 0 }); l.dataset.i = i;
      l.setAttribute("role", "button"); l.setAttribute("aria-haspopup", "menu");
      l.setAttribute("aria-label", `${MAIL[i].t}. ${say[state(i)]}. Open menu.`);
      if (i === flash && !RM) l.animate([{ transform: "scale(1.03)" }, { transform: "none" }], { duration: 300, easing: "ease-out" });
    });
    mosaicAll(editThem);
    rulesLine.innerHTML = rules.length ? rules.map((r) => `${r.kind === "hide_line" ? "Always hide" : "Always show"} “${esc(r.text)}”`).join("<br>") : "No rules yet.";
  }
  let ctxFor = -1, openY = 0;
  function openMenu(i, x, y) {
    ctxFor = i; openY = scrollY;
    const st = state(i), m = MAIL[i], r = rules.find((r) => r.text === m.t);
    const acts = [[st === "none" ? "Hide this once" : "Show this once", "once"]];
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
    const a = e.target.closest("button")?.dataset.a; if (!a) return;
    const i = ctxFor, text = MAIL[i].t;
    if (a === "once") once[i] = state(i) === "none" ? "hide" : "show";
    else { delete once[i]; rules = rules.filter((r) => r.text !== text).concat({ kind: a, text }); }
    closeCtx(); renderEdit(i);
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
    const l = lineOf(e); if (!l || !["Enter", " ", "ContextMenu"].includes(e.key)) return;
    e.preventDefault(); const r = l.getBoundingClientRect(); openMenu(+l.dataset.i, r.left + 12, r.bottom + 4);
  });
  addEventListener("scroll", () => { if (!ctx.hidden && Math.abs(scrollY - openY) > 60) closeCtx(); }, { passive: true });
  document.addEventListener("pointerdown", (e) => { if (!ctx.hidden && !ctx.contains(e.target) && !lineOf(e)) closeCtx(); });
  document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.altKey && e.code === "KeyR") { e.preventDefault(); $("#fix").scrollIntoView({ behavior: RM ? "auto" : "smooth" }); setTimeout(() => $(".ln", editLines)?.focus({ preventScroll: true }), RM ? 0 : 700); }
    if (e.key === "Escape" && !ctx.hidden) { closeCtx(); $(`[data-i="${ctxFor}"]`, editLines)?.focus(); }
  });

  // ---------------------------------------------------------------- hero reveal (one 2.1 s timeline)
  const pill = $(".pill"), word = $(".word"), heroVideo = $(".pill video");
  let anims = [];
  function build() {
    const fs = parseFloat(getComputedStyle(word).fontSize);
    const ease = "cubic-bezier(.4,0,.2,1)", o = { duration: RM ? 0 : 2100, fill: "both" };
    const out = [];
    if (phone()) {
      const W = innerWidth - 40, H = W / 1.85;
      out.push(pill.animate([
        { height: "1.5px", clipPath: "inset(0 50% round 28px)", offset: 0 },
        { height: "1.5px", clipPath: "inset(0 0% round 28px)", offset: .14, easing: "cubic-bezier(.5,0,.3,1)" },
        { height: H * .1 + "px", offset: .3, easing: "cubic-bezier(.45,0,.3,1)" },
        { height: H * .55 + "px", offset: .58, easing: ease },
        { height: H + "px", clipPath: "inset(0 0% round 28px)", offset: 1 }], o));
      out.push(word.animate([{ gap: ".03em", offset: 0 }, { gap: ".03em", offset: .14 }, { gap: ".1em", offset: 1 }], o));
    } else {
      out.push(pill.animate([
        { width: fs * .012 + "px", clipPath: "inset(50% 0 round 99em)", offset: 0 },
        { width: fs * .012 + "px", clipPath: "inset(0% 0 round 99em)", offset: .14, easing: "cubic-bezier(.5,0,.3,1)" },
        { width: fs * .16 + "px", offset: .3, easing: "cubic-bezier(.45,0,.3,1)" },
        { width: fs * 1.81 + "px", offset: .58, easing: ease },
        { width: fs * 3.62 + "px", clipPath: "inset(0% 0 round 99em)", offset: 1 }], o));
      out.push(word.animate([{ gap: ".026em", offset: 0 }, { gap: ".026em", offset: .14 }, { gap: ".05em", offset: .58 }, { gap: ".085em", offset: 1 }], o));
    }
    out.push($(".pill .line").animate([{ opacity: 1, offset: 0 }, { opacity: 1, offset: .14 }, { opacity: 0, offset: .3 }, { opacity: 0 }], o));
    out.push($(".bg").animate([{ opacity: 0, offset: 0 }, { opacity: 0, offset: .45 }, { opacity: 1, offset: .78 }, { opacity: 1 }], o));
    out.push($(".topnav").animate([{ transform: "translateY(-140%)", offset: 0 }, { transform: "translateY(-140%)", offset: .5, easing: "cubic-bezier(.2,.8,.2,1)" }, { transform: "none", offset: .86 }, { transform: "none" }], o));
    out.push($(".hero-foot").animate([{ transform: "translateY(160%)", offset: 0 }, { transform: "translateY(160%)", offset: .52, easing: "cubic-bezier(.2,.8,.2,1)" }, { transform: "none", offset: .9 }, { transform: "none" }], o));
    out.push($(".rule").animate([{ transform: "scaleX(0)", offset: 0 }, { transform: "scaleX(0)", offset: .4 }, { transform: "scaleX(1)", offset: .95 }, { transform: "scaleX(1)" }], o));
    $$(".pill .ic, .pill .live").forEach((el) => out.push(el.animate([{ opacity: 0, offset: 0 }, { opacity: 0, offset: .8 }, { opacity: .9 }], o)));
    return out;
  }
  // after the reveal, drop the animations so the CSS layout (and resizing) takes over
  function start() {
    anims = build();
    Promise.all(anims.map((a) => a.finished)).then(() => { anims.forEach((a) => a.cancel()); anims = []; document.body.classList.add("js-done"); }).catch(() => {});
    if (!RM) heroVideo.play().catch(() => {});
  }

  // ---------------------------------------------------------------- dock, reveal, lazy videos
  const dock = $("#dock"), hero = $(".hero-wrap");
  new IntersectionObserver(([e]) => dock.classList.toggle("on", !e.isIntersecting), { threshold: .12 }).observe(hero);
  const rv = $$(".sec-top, .beats, .cmp, .big-line, .feat, .off-list, .off-vis, .picks, .table, .fpane, .tile, .steps li, .faq-g, .close > *");
  rv.forEach((el, i) => { el.classList.add("rv"); el.style.transitionDelay = `${(i % 3) * 70}ms`; });
  const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }), { rootMargin: "0px 0px -8% 0px" });
  rv.forEach((el) => io.observe(el));
  const vio = new IntersectionObserver((es) => es.forEach((e) => { const v = e.target; if (e.isIntersecting && !RM) v.play().catch(() => {}); else v.pause(); }));
  $$(".lazy-v").forEach((v) => vio.observe(v));

  // ---------------------------------------------------------------- go
  renderEdit();
  document.fonts.ready.then(() => { mosaicAll(); requestAnimationFrame(start); });
  let t; addEventListener("resize", () => { clearTimeout(t); t = setTimeout(() => mosaicAll(), 150); });
})();
