(() => {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const root = document.documentElement, rs = root.style;
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
  const smooth = (a, b, x) => { x = clamp((x - a) / (b - a)); return x * x * (3 - 2 * x); };

  /* ---------------------------------------------------------- pixel mosaic of the real text */
  const off = document.createElement('canvas'), octx = off.getContext('2d', { willReadFrequently: true });
  function paint(span) {
    const r = span.getBoundingClientRect();
    if (!r.width || !r.height) return;
    let cv = span.querySelector(':scope > canvas');
    if (!cv) { cv = document.createElement('canvas'); cv.setAttribute('aria-hidden', 'true'); span.appendChild(cv); }
    const cs = getComputedStyle(span), fs = parseFloat(cs.fontSize) || 16;
    const W = Math.ceil(r.width + 6), H = Math.ceil(fs * 1.18);
    const block = Math.max(4, Math.round(fs * .36));
    const cols = Math.max(2, Math.round(W / block)), rows = Math.max(2, Math.round(H / block));
    off.width = W; off.height = H;
    octx.clearRect(0, 0, W, H);
    octx.font = `${cs.fontStyle} ${cs.fontWeight} ${fs}px ${cs.fontFamily}`;
    octx.textBaseline = 'middle'; octx.fillStyle = '#000';
    octx.fillText(span.textContent, 3, H / 2 + fs * .04);
    const px = octx.getImageData(0, 0, W, H).data;
    const hue = parseFloat(cs.getPropertyValue('--h')) || 250;
    cv.width = cols; cv.height = rows;
    const c = cv.getContext('2d');
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const x0 = Math.floor(i * W / cols), x1 = Math.floor((i + 1) * W / cols), y0 = Math.floor(j * H / rows), y1 = Math.floor((j + 1) * H / rows);
      let s = 0, n = 0;
      for (let y = y0; y < y1; y += 2) for (let x = x0; x < x1; x += 2) { s += px[(y * W + x) * 4 + 3]; n++; }
      const cov = n ? s / n / 255 : 0, jit = ((i * 37 + j * 61) % 9) - 4;
      c.fillStyle = `hsla(${hue}, 62%, ${clamp(86 - cov * 34 + jit, 40, 94)}%, ${(.6 + .4 * clamp(cov * 2.4)).toFixed(2)})`;
      c.fillRect(i, j, 1, 1);
    }
  }
  const paintAll = (scope = document) => $$('.pii', scope).forEach(paint);

  /* ---------------------------------------------------------- hero: fog + You / The call */
  const hero = $('.hero'), cv = $('#fog');
  const gl = cv.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false });
  const U = {};
  if (gl) {
    const vs = `#version 300 es
    void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}`;
    const fs = `#version 300 es
    precision highp float;
    uniform vec2 R;uniform float T,S,K;out vec4 O;
    float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
    float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
      return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
    float fbm(vec2 p){float a=.5,s=0.;mat2 m=mat2(1.6,1.2,-1.2,1.6);p=mat2(.8,.6,-.6,.8)*p+5.3;for(int i=0;i<5;i++){s+=a*n(p);p=m*p;a*=.5;}return s;}
    void main(){
      vec2 uv=gl_FragCoord.xy/R;uv.y=1.-uv.y;
      vec2 p=vec2(uv.x*R.x/R.y,uv.y);
      float t=T*.05;
      vec2 w=vec2(fbm(p*1.3+vec2(t,-t*.6)),fbm(p*1.3+vec2(-t*.8,t)+7.));
      float d=fbm(p*1.9+w*1.7+vec2(t*1.6,-t*1.1+S*.5));
      float e=fbm(p*.9-w+vec2(-t,t*.5)+3.);
      float low=smoothstep(.70,1.03,uv.y+(d-.5)*.34);
      float side=(smoothstep(.2,.0,uv.x+(e-.5)*.28)+smoothstep(.8,1.,uv.x+(e-.5)*.28))*smoothstep(.25,.6,uv.y)*.18;
      float wisps=smoothstep(.5,.78,d)*smoothstep(.22,.5,uv.y)*smoothstep(.86,.6,uv.y)*.14;
      float rest=clamp(low+side+wisps,0.,1.);
      float front=1.02-S*.74;
      float rise=smoothstep(front-.02,front+.26,uv.y+(d-.5)*.5);
      float haze=S*(.3+.46*d);
      float a=clamp(max(rest,max(rise*.97,haze)),0.,1.);
      vec3 c=mix(mix(vec3(.84,.84,.9),vec3(.98,.97,1.),d*1.15),mix(vec3(.15,.17,.29),vec3(.42,.41,.6),d*1.1),K);
      vec2 q=(uv-vec2(.5,.74))*vec2(1.4,2.6);
      c=mix(c,vec3(.66,.56,.98),K*exp(-dot(q,q)*3.)*.38*(1.-S));
      O=vec4(c*a,a);
    }`;
    const sh = (t, s) => { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); return o; };
    const pr = gl.createProgram();
    gl.attachShader(pr, sh(gl.VERTEX_SHADER, vs)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(pr); gl.useProgram(pr);
    for (const u of ['R', 'T', 'S', 'K']) U[u] = gl.getUniformLocation(pr, u);
  } else {
    cv.style.background = 'linear-gradient(180deg, transparent 68%, rgba(243,243,246,.92))';
  }
  function size() {
    if (!gl) return;
    const W = hero.clientWidth, H = hero.clientHeight;
    const w = Math.round(Math.min(W, 960)), h = Math.round(w * H / W);
    if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; gl.viewport(0, 0, w, h); }
  }
  size();

  const SINK = 260, RISE = 860, DEPTH = .3;
  let k = 0, from = 0, target = 0, start = -1e9, swapped = true, animating = false, queued = null, clock = 0, touched = false, heroVisible = true;
  const bYou = $('#bYou'), bCall = $('#bCall');
  const show = n => hero.classList.toggle('m-on', !!n);
  function begin(n, now) { target = n; from = k; start = now; swapped = false; animating = true; }
  function pick(n, user = true) {
    if (user) touched = true;
    if (n === target && queued === null) return;
    bYou.setAttribute('aria-pressed', String(!n)); bCall.setAttribute('aria-pressed', String(!!n));
    if (calm) { target = n; k = n; show(n); write(0, 0, 0, n); return; }
    if (animating) queued = n; else begin(n, clock);
  }
  bYou.onclick = () => pick(0); bCall.onclick = () => pick(1);
  function write(y, s, dip, k2) {
    rs.setProperty('--sink', (y * hero.clientHeight).toFixed(1) + 'px');
    rs.setProperty('--k', k.toFixed(3)); rs.setProperty('--k2', k2.toFixed(3)); rs.setProperty('--dip', dip.toFixed(3));
    if (gl && heroVisible) { gl.uniform2f(U.R, cv.width, cv.height); gl.uniform1f(U.T, clock / 1000); gl.uniform1f(U.S, s); gl.uniform1f(U.K, k); gl.drawArrays(gl.TRIANGLES, 0, 3); }
  }
  function frame(now) {
    clock = now;
    const d = now - start; let y = 0, s = 0, dip = 0, k2 = k;
    if (animating) {
      if (d < SINK) { const x = d / SINK; y = x * x * (3 - 2 * x) * DEPTH; }
      else {
        if (!swapped) { swapped = true; show(target); }
        y = Math.pow(1 - clamp((d - SINK) / RISE), 3.4) * DEPTH;
      }
      s = smooth(0, SINK * .92, d) * (1 - smooth(SINK + 70, SINK + RISE * .92, d));
      dip = smooth(30, 190, d) * (1 - smooth(330, 720, d));
      k = from + (target - from) * smooth(120, 520, d);
      k2 = from + (target - from) * smooth(340, 760, d);
      if (d >= SINK + RISE) {
        animating = false; k = k2 = target; y = s = dip = 0;
        if (queued !== null && queued !== target) { const q = queued; queued = null; begin(q, now); } else queued = null;
      }
    }
    write(y, s, dip, k2);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
  new IntersectionObserver(([e]) => { heroVisible = e.isIntersecting; }).observe(hero);
  // show the trick once, unless the visitor already did
  setTimeout(() => { if (!touched && !calm) pick(1, false); }, 2600);

  /* ---------------------------------------------------------- bar */
  const bar = $('#bar');
  const onScroll = () => bar.classList.toggle('solid', scrollY > hero.offsetHeight - 90);
  addEventListener('scroll', onScroll, { passive: true }); onScroll();
  const navLinks = $$('.links a');
  const secObs = new IntersectionObserver(es => es.forEach(e => {
    if (e.isIntersecting) navLinks.forEach(a => a.classList.toggle('on', a.getAttribute('href') === '#' + e.target.id));
  }), { rootMargin: '-45% 0px -50% 0px' });
  ['hides', 'offline', 'fix', 'setup', 'faq'].forEach(id => { const el = document.getElementById(id); if (el) secObs.observe(el); });

  /* ---------------------------------------------------------- feature scenes: fog rolls in, values go */
  function surge(scene, on) {
    const tip = $('.tip', scene);
    if (calm) { scene.classList.toggle('m-on', on); tip.textContent = on ? 'The call · tap to switch' : 'You · tap to switch'; return; }
    scene.classList.remove('surge'); void scene.offsetWidth; scene.classList.add('surge');
    setTimeout(() => { scene.classList.toggle('m-on', on); tip.textContent = on ? 'The call · tap to switch' : 'You · tap to switch'; }, 820);
  }
  $$('.scene').forEach(sc => {
    sc.insertAdjacentHTML('beforeend', '<span class="tip">You · tap to switch</span>');
    sc.setAttribute('role', 'button'); sc.tabIndex = 0;
    sc.setAttribute('aria-label', 'Switch between your screen and what the call sees');
    const go = () => surge(sc, !sc.classList.contains('m-on'));
    sc.addEventListener('click', go);
    sc.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); go(); } });
    sc.addEventListener('animationend', e => { if (e.animationName === 'surge') sc.classList.remove('surge'); });
  });

  /* ---------------------------------------------------------- reveal + lazy videos */
  const revObs = new IntersectionObserver(es => es.forEach(e => {
    if (!e.isIntersecting) return;
    e.target.classList.add('in'); revObs.unobserve(e.target);
    const sc = e.target.querySelector?.('.scene');
    if (sc && !sc.dataset.done) { sc.dataset.done = 1; setTimeout(() => surge(sc, true), calm ? 0 : 450); }
  }), { threshold: .18, rootMargin: '0px 0px -6% 0px' });
  $$('.rv').forEach((el, i) => { if (calm) el.classList.add('in'); else revObs.observe(el); });
  $$('.tiles .rv').forEach((el, i) => el.style.setProperty('--rd', (i % 3) * .08 + 's'));
  if (calm) $$('.scene').forEach(sc => surge(sc, true));

  const vidObs = new IntersectionObserver(es => es.forEach(e => {
    const v = e.target;
    if (e.isIntersecting) { if (!v.src) v.src = v.dataset.src; if (!calm) v.play().catch(() => {}); }
    else if (v.src) v.pause();
  }), { rootMargin: '400px 0px' });
  $$('video[data-src]').forEach(v => vidObs.observe(v));
  if (calm) $$('video[autoplay]').forEach(v => { v.removeAttribute('autoplay'); v.pause(); });

  /* ---------------------------------------------------------- what it hides */
  const ROWS = [
    ['email', 'Email', 'Reply to ', 'maya.r@northwind.io'],
    ['card', 'Card', 'Card on file ', '4111 1111 1111 1111'],
    [null, 'Left alone', 'Invoice 2291 is overdue'],
    ['key', 'API key', 'STRIPE_KEY=', 'sk_live_51HfQ2Kx9'],
    ['phone', 'Phone', 'Call me on ', '(646) 555-0142'],
    ['password', 'Password', 'password: ', 'Tr0ub4dor&3'],
    [null, 'Left alone', 'Standup moved to 4:30'],
    ['name', 'Name', 'Patient: ', 'Emily Carter'],
    ['id', 'DOB', 'DOB: ', '04/12/1988'],
    ['id', 'MRN', 'MRN: ', '00482113'],
    ['email', 'Email', 'cc: ', 'dana.ruiz@gmail.com'],
    ['id', 'SSN', 'SSN ', '123-45-6789'],
  ];
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
  const line = (pre, val, kind, after = '') => {
    const p = el('p'); p.append(pre);
    if (val) { const s = el('span', 'pii', val); s.dataset.k = kind; p.append(s); }
    if (after) p.append(after);
    return p;
  };
  const ht = $('#htRows');
  ROWS.forEach(([kind, label, pre, val]) => {
    const row = el('div', 'ht-row' + (kind ? '' : ' ok'));
    const k = el('span', 'k', label); if (kind) k.dataset.k = kind;
    const you = line(pre, null); if (val) you.append(val);
    const call = el('div', 'call m-on'); call.append(line(pre, val, kind));
    row.append(k, you, call); ht.append(row);
  });
  const picks = $$('#picks input');
  const total = ROWS.filter(r => r[0]).length; $('#htTotal').textContent = total;
  function count() {
    const offK = new Set(picks.filter(i => !i.checked).map(i => i.dataset.k));
    $('#htCount').textContent = ROWS.filter(r => r[0] && !offK.has(r[0])).length;
  }
  picks.forEach(i => i.addEventListener('change', () => { document.body.classList.toggle('off-' + i.dataset.k, !i.checked); count(); }));
  count();

  /* ---------------------------------------------------------- fix a miss */
  const LINES = [
    { t: 'Invoice 2291 is overdue' },
    { t: 'From: Billing <', v: 'accounts@acme-payroll.co', k: 'email', a: '>' },
    { t: 'Your card ending 4242 was declined.' },
    { t: 'Card on file: ', v: '4111 1111 1111 1111', k: 'card' },
    { t: 'Questions? Call ', v: '(212) 555-0199', k: 'phone' },
    { t: 'Project Blue Heron invoices move to Q1.' },
  ];
  const full = L => L.t + (L.v || '') + (L.a || '');
  const editBox = $('#editLines'), callBox = $('#editCall'), menu = $('#menu'), demo = $('.fix-demo');
  let current = null;
  function renderFix() {
    editBox.replaceChildren(); callBox.replaceChildren();
    LINES.forEach((L, i) => {
      const b = el('button', L.s === 'hide' || L.s === 'once' ? 'r-hide' : L.s === 'show' ? 'r-show' : '', full(L));
      b.type = 'button'; b.setAttribute('aria-haspopup', 'menu'); b.setAttribute('aria-expanded', 'false'); b.dataset.i = i;
      editBox.append(b);
      let p;
      if (L.s === 'hide' || L.s === 'once') { p = el('p'); const s = el('span', 'pii', full(L)); s.dataset.k = 'rule'; p.append(s); }
      else if (L.s === 'show') { p = line(L.t, L.v, L.k, L.a); $$('.pii', p).forEach(s => s.classList.add('show')); }
      else p = line(L.t, L.v, L.k, L.a);
      callBox.append(p);
    });
    requestAnimationFrame(() => paintAll(callBox));
    const r = LINES.filter(L => L.s).map(L => (L.s === 'hide' ? 'Always hide' : L.s === 'show' ? 'Always show' : 'Hidden once') + ` “${full(L).slice(0, 28)}${full(L).length > 28 ? '…' : ''}”`);
    $('#rulesLine').textContent = r.length ? 'Rules: ' + r.join(' · ') : 'No rules yet.';
  }
  function closeMenu(focus) {
    menu.hidden = true;
    const b = current != null && editBox.querySelector(`[data-i="${current}"]`);
    if (b) { b.setAttribute('aria-expanded', 'false'); if (focus) b.focus(); }
    current = null;
  }
  editBox.addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    e.stopPropagation();
    if (current === +b.dataset.i && !menu.hidden) return closeMenu(true);
    closeMenu(false);
    current = +b.dataset.i; b.setAttribute('aria-expanded', 'true');
    const dr = demo.getBoundingClientRect(), br = b.getBoundingClientRect();
    menu.hidden = false;
    menu.style.left = Math.min(br.left - dr.left + 24, dr.width - menu.offsetWidth - 8) + 'px';
    menu.style.top = (br.bottom - dr.top + 6) + 'px';
    menu.querySelector('button').focus();
  });
  editBox.addEventListener('contextmenu', e => { const b = e.target.closest('button'); if (b) { e.preventDefault(); b.click(); } });
  menu.addEventListener('click', e => {
    const a = e.target.closest('button')?.dataset.a; if (!a || current == null) return;
    const i = current;
    LINES[i].s = a === 'reset' ? undefined : a;
    closeMenu(false); renderFix();
    editBox.querySelector(`[data-i="${i}"]`)?.focus();
  });
  menu.addEventListener('keydown', e => {
    const items = $$('button', menu), at = items.indexOf(document.activeElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); items[(at + 1) % items.length].focus(); }
    if (e.key === 'ArrowUp') { e.preventDefault(); items[(at - 1 + items.length) % items.length].focus(); }
  });
  document.addEventListener('click', e => { if (!menu.hidden && !menu.contains(e.target)) closeMenu(false); });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && !menu.hidden) closeMenu(true); });
  renderFix();

  /* ---------------------------------------------------------- switches */
  const wifi = $('#wifiSw');
  wifi.addEventListener('click', () => { const on = wifi.getAttribute('aria-checked') !== 'true'; wifi.setAttribute('aria-checked', String(on)); $('#wifiSub').textContent = on ? 'On · Hush still checks frames on this Mac' : 'Off'; });
  const osw = $('#offlineSw');
  osw.addEventListener('click', () => osw.setAttribute('aria-checked', String(osw.getAttribute('aria-checked') !== 'true')));

  /* ---------------------------------------------------------- paint once fonts are in */
  const ready = () => { paintAll(); size(); };
  (document.fonts ? document.fonts.ready : Promise.resolve()).then(() => requestAnimationFrame(ready));
  let t; addEventListener('resize', () => { clearTimeout(t); t = setTimeout(ready, 150); });
})();
