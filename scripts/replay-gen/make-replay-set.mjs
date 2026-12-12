// Render realistic app screens with planted fake PII and record where each planted string is.
// Usage: node make-replay-set.mjs <outDir>   (needs ~/.agents/bin/shared-chrome acquire veil-replay)
import { chromium } from "playwright-core";
import { writeFileSync, mkdirSync } from "node:fs";

const out = process.argv[2];
mkdirSync(out, { recursive: true });
const P = (s) => `<span data-pii>${s}</span>`;
// "label|value": only the value is private; the label stays readable
const V = (s) => { const [l, v] = s.split("|"); return `${l}${P(v)}`; };

const pii = {
  email: ["priya.nair@finlytics.io", "j.carter@northwind-mail.com", "accounts@acme-payroll.co", "rohan.m@gmail.com"],
  phone: ["+91 98450 12345", "(415) 555-0137", "+1 212 555 0199", "98201 44567"],
  card: ["4242 4242 4242 4242", "5555 5555 5555 4444", "3782 822463 10005"],
  key: ["sk-live-9fA2kQ7xLm3Tz8Wq", "ghp_7HkQ2mZpL9rT4vB8nW1cY6dE", "AKIAIOSFODNN7EXAMPLE", "AIzaSyD-9tSrke72PouQMnMX7Kz"],
  secret: ["password: |Tr0ub4dor&3", "DB_PASSWORD=|hunter2!x", "token = |x9KfQ2mZpL7rT4vB8nW1cY6d"],
  id: ["PAN |BNZPM2501F", "Aadhaar |4821 9034 5512", "SSN |078-05-1120"],
};
const decoys = ["Tue, Dec 8, 10:42 AM", "Order total ₹1,249.00", "Build #4821 passed", "commit 3f9a2c1e", "v2.14.3", "2026-12-08 14:03:22",
  "Sprint 49 retro", "Room 4B, Floor 12", "+3 more", "PR #1294", "Q3 revenue up 12.4%", "Invoice INV-2207"];

const theme = (dark) => dark
  ? { bg: "#1a1d21", panel: "#222529", text: "#d1d2d3", dim: "#9a9b9e", line: "#35373b", accent: "#4a9eff" }
  : { bg: "#ffffff", panel: "#f4f5f7", text: "#1d1c1d", dim: "#616061", line: "#e1e2e4", accent: "#1264a3" };

const base = (t, fs, body, mono = false) => `<!doctype html><html><head><meta charset="utf-8"><style>
*{box-sizing:border-box} body{margin:0;background:${t.bg};color:${t.text};font:${fs}px/1.5 ${mono ? "Menlo,monospace" : "-apple-system,Helvetica,sans-serif"};height:100vh;overflow:hidden}
.dim{color:${t.dim}} .row{display:flex} .side{width:240px;background:${t.panel};height:100vh;padding:14px;border-right:1px solid ${t.line}}
.main{flex:1;padding:18px 24px;overflow:hidden} .msg{margin:0 0 14px} .who{font-weight:700} table{border-collapse:collapse;width:100%}
td,th{border:1px solid ${t.line};padding:6px 10px;text-align:left} .field{border:1px solid ${t.line};border-radius:6px;padding:8px 10px;margin:4px 0 12px;width:420px}
h1,h2{margin:0 0 12px} .k{color:${t.accent}}</style></head><body>${body}</body></html>`;

const slack = (t, fs) => base(t, fs, `<div class="row"><div class="side"><b>Acme Inc</b><p class="dim"># general<br># eng-backend<br># payments<br># random<br>Direct messages<br>Priya Nair<br>Jordan Carter</p></div>
<div class="main"><h2># payments</h2>
<p class="msg"><span class="who">Priya Nair</span> <span class="dim">10:41 AM</span><br>Can someone check the refund for ${P(pii.email[3])}? They called from ${P(pii.phone[0])}.</p>
<p class="msg"><span class="who">Jordan Carter</span> <span class="dim">10:43 AM</span><br>Looking. ${decoys[3]} should fix the webhook. ${decoys[9]} is up.</p>
<p class="msg"><span class="who">Sam Lee</span> <span class="dim">10:44 AM</span><br>Staging key if you need it: ${P(pii.key[0])}</p>
<p class="msg"><span class="who">Priya Nair</span> <span class="dim">10:46 AM</span><br>Thanks! ${decoys[1]} was charged twice on card ending 4242.</p>
<p class="msg"><span class="who">Jordan Carter</span> <span class="dim">10:52 AM</span><br>Test card for QA: ${P(pii.card[0])}, any CVC. ${decoys[6]} notes are in the doc.</p>
<p class="msg"><span class="who">Sam Lee</span> <span class="dim">11:02 AM</span><br>Reminder: ${decoys[7]} for the offsite. ${decoys[10]}.</p></div></div>`);

const email = (t, fs) => base(t, fs, `<div class="row"><div class="side" style="width:320px"><b>Inbox</b><p>Northwind Billing<br><span class="dim">${decoys[11]} is ready</span></p>
<p>GitHub<br><span class="dim">${decoys[2]} on main</span></p><p>HR Team<br><span class="dim">Payroll documents for December</span></p><p>Calendar<br><span class="dim">${decoys[0]}</span></p></div>
<div class="main"><h2>Payroll documents for December</h2><p class="dim">From: HR Team &lt;${P(pii.email[2])}&gt;<br>To: ${P(pii.email[0])}</p>
<p>Hi Priya,</p><p>Please confirm your details before the run on Friday. We have your ${V(pii.id[0])} and bank card ${P(pii.card[1])} on file.</p>
<p>If anything changed, reply to this email or call payroll at ${P(pii.phone[1])}.</p><p>The portal login is temporary: ${V(pii.secret[0])}</p>
<p>Thanks,<br>Meera<br>People Operations · ${decoys[7]}<br>${P(pii.phone[2])}</p></div></div>`);

const editor = (t, fs) => base(t, fs, `<div class="row"><div class="side" style="width:220px"><b>EXPLORER</b><p class="dim">src/<br>&nbsp; main.rs<br>&nbsp; config.rs<br>.env<br>Cargo.toml<br>README.md</p></div>
<div class="main"><p class="dim">.env</p>
<div>1&nbsp; <span class="k">APP_ENV</span>=staging</div><div>2&nbsp; <span class="k">PORT</span>=8080</div>
<div>3&nbsp; OPENAI_API_KEY=${P(pii.key[0])}</div><div>4&nbsp; ${V(pii.secret[1])}</div>
<div>5&nbsp; AWS_ACCESS_KEY_ID=${P(pii.key[2])}</div><div>6&nbsp; <span class="k">LOG_LEVEL</span>=debug</div>
<div>7&nbsp; GITHUB_TOKEN=${P(pii.key[1])}</div><div>8&nbsp; <span class="k">RELEASE</span>=${decoys[4]}</div>
<div>9&nbsp; <span class="k">SUPPORT_EMAIL</span>=${P(pii.email[1])}</div><div>10 # ${decoys[5]} rotated by ops</div>
<div>11 <span class="k">MAPS_KEY</span>=${P(pii.key[3])}</div></div></div>`, true);

const terminal = (t, fs) => base(t, fs, `<div class="main"><div>~/acme $ git log --oneline -3</div><div class="dim">${decoys[3]} fix webhook retries (${decoys[9]})</div>
<div class="dim">a71c09d bump ${decoys[4]}</div><div>~/acme $ export AWS_ACCESS_KEY_ID=${P(pii.key[2])}</div>
<div>~/acme $ curl -H 'Authorization: Bearer ${P(pii.key[0])}' https://api.acme.dev/v1/me</div>
<div class="dim">{"name":"Priya Nair","email":"${P(pii.email[0])}","phone":"${P(pii.phone[3])}"}</div>
<div>~/acme $ cargo test</div><div class="dim">test result: ok. 214 passed; 0 failed; finished in 3.21s</div>
<div class="dim">${decoys[2]} · ${decoys[5]}</div><div>~/acme $ mysql -u root -p${P("Sup3rS3cret!")}</div><div>~/acme $ █</div></div>`, true);

const checkout = (t, fs) => base(t, fs, `<div class="main"><h1>Checkout</h1><p class="dim">${decoys[1]} · 3 items</p>
<div>Full name</div><div class="field">Priya Nair</div><div>Email</div><div class="field">${P(pii.email[0])}</div>
<div>Phone</div><div class="field">${P(pii.phone[0])}</div><div>Card number</div><div class="field">${P(pii.card[2])}</div>
<div>Expiry · CVC</div><div class="field">09/28 · 123</div><div>Billing address</div><div class="field">${decoys[7]}, MG Road, Bengaluru 560001</div>
<p class="dim">Delivery ${decoys[0]} · ${decoys[8]}</p></div>`);

const sheet = (t, fs) => base(t, fs, `<div class="main"><h2>Employees · December</h2><table><tr><th>Name</th><th>Email</th><th>Phone</th><th>ID</th><th>Salary</th></tr>
<tr><td>Priya Nair</td><td>${P(pii.email[0])}</td><td>${P(pii.phone[0])}</td><td>${V(pii.id[0])}</td><td>₹2,40,000</td></tr>
<tr><td>Jordan Carter</td><td>${P(pii.email[1])}</td><td>${P(pii.phone[1])}</td><td>${V(pii.id[2])}</td><td>$12,500</td></tr>
<tr><td>Rohan Mehta</td><td>${P(pii.email[3])}</td><td>${P(pii.phone[3])}</td><td>${V(pii.id[1])}</td><td>₹1,85,000</td></tr>
<tr><td>Team total</td><td></td><td></td><td>${decoys[11]}</td><td>${decoys[10]}</td></tr></table>
<p class="dim">Last updated ${decoys[5]} · ${decoys[6]}</p></div>`);

const docs = (t, fs) => base(t, fs, `<div class="main" style="max-width:900px"><h1>Onboarding guide</h1><p>Welcome to Acme! This page covers your first week. ${decoys[6]} is on Friday in ${decoys[7]}.</p>
<p>Your manager will share access. For VPN problems, email ${P(pii.email[1])} or call the help desk on ${P(pii.phone[2])}.</p>
<p>Do not paste secrets in chat. The shared staging login (${V(pii.secret[2])}) is rotated weekly.</p>
<p>Release notes for ${decoys[4]} and ${decoys[9]} are linked below. ${decoys[10]}.</p><p class="dim">Last edited ${decoys[0]}</p></div>`);

const templates = { slack, email, editor, terminal, checkout, sheet, docs };
const sizes = [{ w: 1512, h: 982, fs: 13 }, { w: 1920, h: 1080, fs: 15 }];
const browser = await chromium.connectOverCDP("http://127.0.0.1:9333");
const truth = {};
try {
  for (const [name, fn] of Object.entries(templates)) {
    for (const dark of [false, true]) {
      for (const s of sizes) {
        if (name === "terminal" && !dark) continue;
        const ctx = await browser.newContext({ viewport: { width: s.w, height: s.h }, deviceScaleFactor: 1 });
        try {
          const page = await ctx.newPage();
          await page.setContent(fn(theme(dark), s.fs));
          // one rect per rendered row, so a wrapped item is measured where its text actually is
          const rects = await page.$$eval("[data-pii]", (els) => els.map((e) => ({ text: e.textContent,
            rects: [...e.getClientRects()].filter((r) => r.width > 0).map((r) => ({ x: r.x, y: r.y, w: r.width, h: r.height })) })));
          const file = `${name}-${dark ? "dark" : "light"}-${s.w}.png`;
          await page.screenshot({ path: `${out}/${file}` });
          truth[file] = rects.filter((r) => r.rects.length && r.rects[0].y < s.h);
        } finally { await ctx.close(); }
      }
    }
  }
} finally { await browser.close(); }
writeFileSync(`${out}/truth.json`, JSON.stringify(truth, null, 1));
console.log(Object.keys(truth).length, "screens,", Object.values(truth).reduce((a, r) => a + r.length, 0), "planted items");
