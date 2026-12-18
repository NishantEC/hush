(() => {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const RM = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ------------------------------------------------------------ mosaic
  const HUE = { email: 330, card: 22, phone: 45, key: 95, id: 190, password: 262, name: 295 };
  function seed(s) { let h = 2166136261; for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return () => ((h = Math.imul(h ^ (h >>> 15), 2246822507) ^ Math.imul(h ^ (h >>> 13), 3266489909)) >>> 0) / 4294967296; }
  function mosaic(el, force) {
    const old = el.querySelector(':scope > canvas');
    if (old && !force) return; if (old) old.remove();
    const w = el.offsetWidth + 6, h = el.offsetHeight + 4; if (!w || !h) return;
    const b = 7, cols = Math.max(2, Math.ceil(w / b)), rows = Math.max(2, Math.ceil(h / b));
    const c = document.createElement('canvas'); c.width = cols; c.height = rows; c.setAttribute('aria-hidden', 'true');
    const x = c.getContext('2d'), r = seed(el.textContent + cols), hu = HUE[el.dataset.k] ?? 262;
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      x.fillStyle = `hsl(${hu + (r() - .5) * 40} ${52 + r() * 18}% ${68 + r() * 20}%)`; x.fillRect(i, j, 1, 1);
    }
    el.appendChild(c);
  }
  const mosaicAll = (root = document, force) => $$('.pii', root).forEach(p => mosaic(p, force));

  // ------------------------------------------------------------ dive
  const P = (s, k) => `<span class="pii" data-k="${k}">${s}</span>`;
  const CASES = [
    { title: 'Mail — Payroll documents', t: 'Payroll email', rows: [['hidden', '5 values'], ['kinds', 'name · email · SSN · card'], ['checked', 'on this Mac']],
      k: '// your inbox', d: '— a payroll email in a screen share. The call reads the email, not the numbers.',
      html: `<h3>Payroll documents for December</h3><p class="meta">From HR Team &lt;${P('people-ops@northwind.io', 'email')}&gt; · to ${P('sarah.chen@northwind.io', 'email')}</p>
      <p>Hi ${P('Sarah Chen', 'name')},</p><p>Your W-2 is ready. We have your SSN on file as ${P('078-05-1120', 'id')}. Reimbursements go to the card ending ${P('4111 1111 1111 1111', 'card')}.</p><p>Questions? Call me on ${P('(212) 555-0199', 'phone')}.</p>` },
    { title: 'Chat — #payments', t: 'Team chat', rows: [['hidden', '3 values'], ['kinds', 'key · phone · email'], ['checked', 'on this Mac']],
      k: '// your keys', d: '— a live API key pasted into chat. It is pixelated before the frame leaves your Mac.',
      html: `<div class="msg"><i class="av" style="background:#f3c6d8"></i><p class="who">Jake <small>10:41</small></p><p>Rotating prod now, new key is ${P('sk_live_9fQ2xLm7Rv3TbW8n', 'key')}</p></div>
      <div class="msg"><i class="av" style="background:#cfe6dc"></i><p class="who">Dana <small>10:42</small></p><p>Thanks. If it breaks, I'm on ${P('(646) 555-0142', 'phone')}</p></div>
      <div class="msg"><i class="av" style="background:#dcd4f7"></i><p class="who">Megan <small>10:44</small></p><p>Send the vendor invoice to ${P('billing@acme-supply.com', 'email')} please</p></div>` },
    { title: 'Chart — Patient summary', t: 'Patient chart', rows: [['hidden', '5 values'], ['kinds', 'name · DOB · MRN · ID'], ['checked', 'on this Mac']],
      k: '// your records', d: '— a patient chart in a care-team call. Labelled numbers are hidden too.',
      html: `<h3>Patient summary</h3><p class="meta">Seen by ${P('Dr. Daniel Brooks', 'name')} on Tuesday</p>
      <dl class="kv"><dt>Patient</dt><dd>${P('Emily Carter', 'name')}</dd><dt>DOB</dt><dd>${P('04/12/1988', 'id')}</dd><dt>MRN</dt><dd>${P('00482113', 'id')}</dd><dt>Member ID</dt><dd>${P('XGH4482019', 'id')}</dd><dt>Plan</dt><dd>Follow-up in 6 weeks</dd></dl>` },
  ];
  const dive = $('.dive'), stage = $('#stage'), win = $('#win'), wbody = $('#wbody'), beam = $('#beam');
  const wm = $('#wm'), heroCopy = $('#heroCopy'), hint = $('#hint');
  const H0 = .1, H1 = .3; // hero hold until H0, dive until H1, then three cases
  let cur = -1, filled = -1, arrived = false, sweepT = [];

  function fill(n) {
    if (filled === n) return; filled = n;
    const C = CASES[n];
    $('#wtitle').textContent = C.title; wbody.innerHTML = C.html; mosaicAll(wbody);
    $('#tt').textContent = C.t; $('#tr').innerHTML = C.rows.map(([a, b]) => `<p>${a.toUpperCase()}<span>${b}</span></p>`).join('');
    $('#dk').textContent = C.k; $('#dp').textContent = C.d; $('#dn').textContent = `0${n + 1} / 03`;
    $('#nextLbl').innerHTML = n === 2 ? 'keep <br>scrolling' : 'next <br>screen';
  }
  function sweep() {
    sweepT.forEach(clearTimeout); sweepT = [];
    const piis = $$('.pii', wbody); piis.forEach(p => p.classList.remove('on'));
    if (RM) { piis.forEach(p => p.classList.add('on')); return; }
    const D = 1000;
    beam.getAnimations().forEach(a => a.cancel());
    beam.animate([{ opacity: 1, transform: 'translateX(-90px)' }, { opacity: 1, transform: 'translateX(880px)', offset: .92 }, { opacity: 0, transform: 'translateX(900px)' }], { duration: D * 1.1, easing: 'cubic-bezier(.45,0,.55,1)' });
    piis.forEach(p => { let x = p.offsetLeft + p.offsetWidth, e = p.offsetParent; while (e && e !== win) { x += e.offsetLeft; e = e.offsetParent; } sweepT.push(setTimeout(() => p.classList.add('on'), Math.min(.98, x / 880) * D)); });
  }
  function unhide() { sweepT.forEach(clearTimeout); $$('.pii', wbody).forEach(p => p.classList.remove('on')); }

  function poses() {
    const W = stage.clientWidth, H = stage.clientHeight, phone = W <= 820;
    let a, b;
    if (phone) {
      const k = (W * 1.15) / 880; a = { x: (W - 880 * k) / 2 + W * .06, y: H * .5, k, rx: 10, ry: 0, rz: -2 };
      const top = Math.min(H * .5, $('.desc').offsetTop + $('.desc').offsetHeight + 18), room = H - top - 76, k2 = Math.min((W - 24) / 880, room / 540);
      b = { x: (W - 880 * k2) / 2, y: top + (room - 540 * k2) / 2, k: k2, rx: 0, ry: 0, rz: 0 };
    } else {
      const k = Math.min(W * .54 / 880, H * .56 / 540); a = { x: (W - 880 * k) / 2 + W * .04, y: H - 540 * k * .86, k, rx: 14, ry: -10, rz: 2.5 };
      const k2 = Math.min(W * .56 / 880, (H - 150) / 540); b = { x: (W - 880 * k2) / 2 - W * .035, y: 70 + (H - 70 - 540 * k2) / 2 - 10, k: k2, rx: 0, ry: 0, rz: 0 };
    }
    return [a, b];
  }
  const ease = t => t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
  const lerp = (a, b, t) => a + (b - a) * t;
  function progress() { const r = dive.getBoundingClientRect(), span = dive.offsetHeight - innerHeight; return Math.min(1, Math.max(0, -r.top / span)); }
  function frame() {
    const p = progress(), t = ease(Math.min(1, Math.max(0, (p - H0) / (H1 - H0))));
    const [a, b] = poses(), q = {}; for (const k in a) q[k] = lerp(a[k], b[k], t);
    win.style.transform = `translate(${q.x}px, ${q.y}px) scale(${q.k}) perspective(1800px) rotateX(${q.rx}deg) rotateY(${q.ry}deg) rotateZ(${q.rz}deg)`;
    const fade = Math.max(0, 1 - t * 3.2);
    wm.style.opacity = fade; wm.style.transform = `translateY(${-t * 90}px)`;
    heroCopy.style.opacity = fade; heroCopy.style.transform = `translateY(${-t * 60}px)`;
    hint.style.opacity = p < .03 ? 1 : 0;
    heroCopy.style.visibility = wm.style.visibility = fade ? 'visible' : 'hidden';
    const isCase = t >= .995;
    stage.classList.toggle('is-case', isCase);
    if (!isCase) { if (arrived || cur !== -1) { arrived = false; cur = -1; fill(0); unhide(); } return; }
    const n = Math.min(2, Math.floor((p - H1) / (1 - H1) * 3));
    if (n !== cur) { cur = n; arrived = true; if (filled !== n) { wbody.style.opacity = 0; setTimeout(() => { fill(n); wbody.style.opacity = 1; sweep(); }, RM ? 0 : 220); } else sweep(); }
  }
  const caseTop = n => dive.offsetTop + (H1 + (n + .5) * (1 - H1) / 3) * (dive.offsetHeight - innerHeight);
  const go = y => scrollTo({ top: y, behavior: RM ? 'auto' : 'smooth' });
  $('#next').onclick = () => go(cur >= 2 ? dive.offsetTop + dive.offsetHeight - innerHeight + 2 : caseTop(cur + 1));
  $('#prev').onclick = () => go(cur <= 0 ? dive.offsetTop : caseTop(cur - 1));
  win.addEventListener('click', () => go(cur < 0 ? caseTop(0) : cur >= 2 ? dive.offsetTop + dive.offsetHeight - innerHeight + 2 : caseTop(cur + 1)));
  win.style.cursor = 'pointer';
  let raf = 0; const onScroll = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; frame(); }); };
  addEventListener('scroll', onScroll, { passive: true });

  // ------------------------------------------------------------ reveals + feature sweeps
  const io = new IntersectionObserver(es => es.forEach(e => {
    if (!e.isIntersecting) return; e.target.classList.add('in'); io.unobserve(e.target);
    const w = e.target.querySelector('.sweep'); if (w) featSweep(w);
  }), { threshold: .18, rootMargin: '0px 0px -6% 0px' });
  function featSweep(w) {
    const piis = $$('.pii', w), sb = $('.sbeam', w);
    if (RM) return piis.forEach(p => p.classList.add('on'));
    const W = w.offsetWidth, D = 1100;
    setTimeout(() => {
      sb.animate([{ opacity: 1, transform: 'translateX(-70px)' }, { opacity: 1, transform: `translateX(${W}px)`, offset: .92 }, { opacity: 0, transform: `translateX(${W + 20}px)` }], { duration: D * 1.1, easing: 'cubic-bezier(.45,0,.55,1)' });
      piis.forEach(p => { const r = p.getBoundingClientRect(), wr = w.getBoundingClientRect(); setTimeout(() => p.classList.add('on'), Math.min(.98, (r.right - wr.left) / wr.width) * D); });
    }, 450);
  }

  // ------------------------------------------------------------ what it hides
  const scanWin = $('#scanWin'), picks = $$('#picks input');
  let view = 'call';
  function renderScan() {
    const off = new Set(picks.filter(i => !i.checked).map(i => i.dataset.k));
    let hid = 0; const all = $$('.pii', scanWin);
    all.forEach(p => { const on = view === 'call' && !off.has(p.dataset.k); p.classList.toggle('on', on); if (on) hid++; });
    const shown = all.length - all.filter(p => !off.has(p.dataset.k)).length;
    $('#scanTitle').textContent = view === 'call' ? 'What the call sees' : 'What you see';
    $('#cnt').textContent = view === 'call' ? `${hid} hidden` : 'Your view';
    $('#cntShown').textContent = view === 'call' ? (shown ? `${shown} value${shown > 1 ? 's' : ''} you let through` : '2 lines of plain text') : 'everything, sharp';
  }
  picks.forEach(i => i.addEventListener('change', renderScan));
  $$('.seg .tag').forEach(b => b.addEventListener('click', () => {
    view = b.dataset.view; $$('.seg .tag').forEach(x => { const on = x === b; x.classList.toggle('on', on); x.setAttribute('aria-pressed', on); }); renderScan();
  }));

  // ------------------------------------------------------------ fixing a miss
  const MAIL = [
    { t: 'Invoice 2291 is overdue', v: null, subj: true },
    { t: 'From: Billing <accounts@acme-payroll.co>', v: '<accounts@acme-payroll.co>', k: 'email' },
    { t: 'Your card ending 4242 was declined.', v: null },
    { t: 'Card on file: 4111 1111 1111 1111', v: '4111 1111 1111 1111', k: 'card' },
    { t: 'Questions? Call (212) 555-0199', v: '(212) 555-0199', k: 'phone' },
    { t: 'Project Blue Heron invoices move to Q1.', v: null },
  ];
  let rules = [], once = {};
  const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  function state(i) {
    if (once[i] === 'hide') return 'line'; if (once[i] === 'show') return 'none';
    const r = rules.find(r => r.text === MAIL[i].t); if (r) return r.kind === 'hide' ? 'line' : 'none';
    return MAIL[i].v ? 'value' : 'none';
  }
  const say = { value: 'value hidden', line: 'line hidden', none: 'visible to the call' };
  function themHTML(m, st) {
    const c = m.subj ? ' class="subj"' : '';
    if (st === 'line') return `<p${c}><span class="pii on" data-k="password">${esc(m.t)}</span></p>`;
    if (st === 'value') { const k = m.t.indexOf(m.v); return `<p${c}>${esc(m.t.slice(0, k))}<span class="pii on" data-k="${m.k}">${esc(m.v)}</span>${esc(m.t.slice(k + m.v.length))}</p>`; }
    return `<p${c}>${esc(m.t)}</p>`;
  }
  const editLines = $('#editLines'), editThem = $('#editThem'), ctx = $('#ctx');
  function renderEdit(flash = -1) {
    editLines.innerHTML = MAIL.map((m, i) => `<button type="button" class="ln${m.subj ? ' subj' : ''}${i === flash ? ' flash' : ''}" data-i="${i}" aria-haspopup="menu">${esc(m.t)}<span class="tagv">${say[state(i)]}</span></button>`).join('');
    editThem.innerHTML = MAIL.map((m, i) => themHTML(m, state(i))).join('');
    mosaicAll(editThem);
    $('#rulesRows').innerHTML = rules.length ? rules.map(r => `<p>${r.kind === 'hide' ? 'ALWAYS HIDE' : 'ALWAYS SHOW'}<span>“${esc(r.text.length > 28 ? r.text.slice(0, 27) + '…' : r.text)}”</span></p>`).join('') : '<p>NONE YET<span>saved in one small file</span></p>';
  }
  let ctxFor = -1;
  function openMenu(i, btn) {
    ctxFor = i; const st = state(i), r = rules.find(r => r.text === MAIL[i].t), acts = [];
    if (st !== 'line') acts.push(['Hide this line once', 'hide1']);
    if (st === 'line' || st === 'value') acts.push(['Show this line once', 'show1']);
    if (r?.kind !== 'hide') acts.push(['Always hide this line', 'hide']);
    if (r?.kind !== 'show') acts.push(['Always show this line', 'show']);
    if (r || once[i]) acts.push(['Reset to what Hush found', 'reset']);
    ctx.innerHTML = `<p>Now: ${say[st]}</p>` + acts.map(([l, a]) => `<button type="button" role="menuitem" data-a="${a}">${l}</button>`).join('');
    const sec = $('#fix').getBoundingClientRect(), br = btn.getBoundingClientRect();
    ctx.hidden = false;
    const left = Math.min(br.left - sec.left + 40, sec.width - ctx.offsetWidth - 8);
    ctx.style.left = Math.max(8, left) + 'px'; ctx.style.top = (br.bottom - sec.top + 6) + 'px';
    $('button', ctx).focus();
  }
  const closeCtx = () => { ctx.hidden = true; };
  editLines.addEventListener('click', e => { const b = e.target.closest('.ln'); if (b) { e.stopPropagation(); openMenu(+b.dataset.i, b); } });
  editLines.addEventListener('contextmenu', e => { const b = e.target.closest('.ln'); if (b) { e.preventDefault(); openMenu(+b.dataset.i, b); } });
  ctx.addEventListener('click', e => {
    const a = e.target.closest('button')?.dataset.a; if (!a) return; const i = ctxFor, text = MAIL[i].t;
    delete once[i]; rules = rules.filter(r => r.text !== text);
    if (a === 'hide1') once[i] = 'hide'; if (a === 'show1') once[i] = 'show';
    if (a === 'hide' || a === 'show') rules.push({ kind: a, text });
    closeCtx(); renderEdit(i); $(`.ln[data-i="${i}"]`, editLines)?.focus({ preventScroll: true });
  });
  ctx.addEventListener('keydown', e => {
    const list = $$('button', ctx), k = list.indexOf(document.activeElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); list[(k + 1) % list.length].focus(); }
    if (e.key === 'ArrowUp') { e.preventDefault(); list[(k - 1 + list.length) % list.length].focus(); }
  });
  document.addEventListener('click', e => { if (!ctx.hidden && !e.target.closest('#ctx')) closeCtx(); });
  addEventListener('keydown', e => { if (e.key === 'Escape' && !ctx.hidden) { closeCtx(); $(`.ln[data-i="${ctxFor}"]`, editLines)?.focus(); } });

  // ------------------------------------------------------------ switch + cta video
  const sw = $('#offlineSw');
  sw.addEventListener('click', () => {
    const on = sw.getAttribute('aria-checked') !== 'true'; sw.setAttribute('aria-checked', on);
    $('#swText').innerHTML = on ? 'With <i>Never go online</i> on, Hush won’t connect at all.' : 'Hush goes online only to download a model, when you click Download.';
  });
  const cv = $('.cta-bg video');
  new IntersectionObserver(([e]) => {
    if (e.isIntersecting) { if (!cv.src) cv.src = cv.dataset.src; if (!RM) cv.play().catch(() => {}); } else cv.pause();
  }).observe($('.cta'));

  // ------------------------------------------------------------ boot
  function boot() {
    fill(0); mosaicAll(); renderScan(); renderEdit(); frame();
    $$('.rv').forEach(el => io.observe(el));
    if (RM) return;
    const e = 'cubic-bezier(.2,.8,.2,1)';
    $$('.tags .tag').forEach((t, n) => t.animate([{ opacity: 0, transform: 'translateY(-40px) rotate(-4deg)' }, { opacity: 1, transform: 'none' }], { duration: 700, delay: 120 + n * 70, easing: 'cubic-bezier(.3,1.5,.5,1)', fill: 'backwards' }));
    if (progress() < .02) {
      wm.animate([{ clipPath: 'inset(100% 0 0 0)', translate: '0 60px' }, { clipPath: 'inset(0)', translate: '0 0' }], { duration: 1100, delay: 260, easing: e, fill: 'backwards' });
      $('.script').animate([{ opacity: 0, clipPath: 'inset(0 100% 0 0)' }, { opacity: 1, clipPath: 'inset(0)' }], { duration: 900, delay: 1000, easing: 'cubic-bezier(.5,0,.3,1)', fill: 'backwards' });
      $('.hero-sub').animate([{ opacity: 0, translate: '0 16px' }, { opacity: 1, translate: '0 0' }], { duration: 800, delay: 1400, easing: e, fill: 'backwards' });
      win.animate([{ opacity: 0, translate: '0 120px' }, { opacity: 1, translate: '0 0' }], { duration: 1200, delay: 500, easing: e, fill: 'backwards' });
    }
  }
  document.fonts.ready.then(boot);
  let rt; addEventListener('resize', () => { clearTimeout(rt); rt = setTimeout(() => { frame(); mosaicAll(document, true); renderScan(); $$('.pii', wbody).forEach(p => p.classList.toggle('on', arrived)); }, 150); });
})();
