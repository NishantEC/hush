// Seeded, deterministic generator of replay screens with fresh planted PII and hard-negative decoys.
// Screen i of seed S depends only on (S, i), so any batch can be regenerated or sliced on its own.
//
//   node make-replay-big.mjs --seed 1 --count 500 [--start 0] --out tests/replay-big/1/b0
//
// Needs the shared Chrome (this script acquires and releases it: `shared-chrome acquire replay-big`).
// Writes <out>/*.png and <out>/truth.json:
//   { "<file>": { meta: {template, font, size, theme, scale, w, h},
//                 items:  [{ text, kind, sub, labeled, rects:[{x,y,w,h}] }],      // must be hidden
//                 decoys: [{ text, sub, rects:[...] }] } }                          // must NOT be hidden
// Rects are in CSS px = the point size the app sees. 2x screens are PNGs at 2x; veil-replay downsamples them.
import { writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import os from "node:os";

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SEED = Number(arg("--seed", "1"));
const COUNT = Number(arg("--count", "50"));
const START = Number(arg("--start", "0"));
const OUT = arg("--out", `tests/replay-big/${SEED}/b${START}`);
const PW = process.env.PLAYWRIGHT_CORE || "/Users/nish/mirage-spike/shots-tool/node_modules/playwright-core/index.mjs";
const SC = `${os.homedir()}/.agents/bin/shared-chrome`;
const LEASE = "replay-big";

import { hash32, rng, FIRST, LAST, DOMAINS, pick, ri, digits, ALNUM, rstr, rkey, luhnCheck, cardNumber, VD, VP, VINV, verhoeff, aadhaar, pan, ssn, dob, mrn, member, phone, slug, email, apiKey, WORDS, secret, MON, DECOY, DECOY_KINDS, hsl, lum, theme, FONTS, esc, makeCtx, FILLER, proseLine } from "./replay-lib.mjs";

// each template returns { body, css? }
const TEMPLATES = {
  chat(c, t) {
    const people = Array.from({ length: 6 }, () => c.nm().join(" "));
    const msgs = Array.from({ length: 60 }, () => `<p class="msg"><span class="who">${pick(c.r, people)}</span> <span class="dim">${ri(c.r, 1, 12)}:${String(ri(c.r, 0, 59)).padStart(2, "0")} ${pick(c.r, ["AM", "PM"])}</span><br>${proseLine(c)}</p>`).join("");
    return { body: `<div class="row"><div class="side"><b>Acme Inc</b><p class="dim"># general<br># eng-backend<br># payments<br># random<br>Direct messages<br>${people.slice(0, 3).join("<br>")}</p></div><div class="main"><h2># ${pick(c.r, ["payments", "support", "ops", "billing"])}</h2><div id="flow">${msgs}</div></div></div>` };
  },
  email(c) {
    const [a, b] = [c.nm(), c.nm()];
    const body = Array.from({ length: 40 }, () => `<p>${proseLine(c)}</p>`).join("");
    return { body: `<div class="row"><div class="side" style="width:18em"><b>Inbox</b><p>Northwind Billing<br><span class="dim">${c.dec("invoice")} is ready</span></p><p>GitHub<br><span class="dim">${c.dec("ticket")} on main</span></p><p>HR Team<br><span class="dim">Documents for December</span></p></div>
<div class="main"><h2>${pick(c.r, ["Payroll documents for December", "Re: account verification", "Your order has shipped", "Onboarding checklist"])}</h2><p class="dim">From: ${c.span("name", { text: a.join(" "), sub: "name" }, false)} &lt;${c.pii("email")}&gt;<br>To: ${c.pii("email")}<br>Date: ${c.dec("date")}</p><div id="flow"><p>Hi ${c.span("name", { text: b[0] + " " + b[1], sub: "name" }, false)},</p>${body}</div></div></div>` };
  },
  editor(c) {
    const envKeys = [["OPENAI_API_KEY", "sk-live", "key"], ["STRIPE_SECRET_KEY", "sk_test", "key"], ["AWS_ACCESS_KEY_ID", "akia", "key"], ["GITHUB_TOKEN", "ghp", "key"], ["MAPS_API_KEY", "aiza", "key"], ["DB_PASSWORD", null, "secret"], ["ADMIN_PASSWORD", null, "secret"], ["SUPPORT_EMAIL", null, "email"], ["OWNER_PHONE", null, "phone"]];
    const plain = () => pick(c.r, [() => `<span class="k">${pick(c.r, ["APP_ENV", "LOG_LEVEL", "PORT", "REGION", "TIMEOUT_MS"])}</span>=${pick(c.r, ["staging", "debug", "8080", "us-east-1", "3000"])}`, () => `<span class="k">RELEASE</span>=${c.dec("version")}`, () => `# ${c.dec("date")} rotated by ops (${c.dec("ticket")})`, () => `<span class="k">GIT_SHA</span>=${c.dec("commit")}`, () => `<span class="k">BUILD_ID</span>=${c.dec("order")}`])();
    const json = () => { const n = c.nm(); return `{ <span class="k">"name"</span>: "${c.span("name", { text: n.join(" "), sub: "name" }, true)}", <span class="k">"email"</span>: "${c.span("email", email(c.r, n), true)}", <span class="k">"phone"</span>: "${c.span("phone", phone(c.r), true)}" },`; };
    const line = () => {
      const f = c.r();
      if (f < 0.4) { const [k, w, kind] = pick(c.r, envKeys); const v = kind === "key" ? apiKey(c.r, w) : kind === "secret" ? secret(c.r) : kind === "email" ? email(c.r) : phone(c.r); return `${k}=${c.span(kind, v, true)}`; }
      if (f < 0.55) return json();
      if (f < 0.65) return `const KEY = "${c.span("key", apiKey(c.r), false)}";`;
      return plain();
    };
    const lines = Array.from({ length: 80 }, (_, i) => `<div>${String(i + 1).padStart(2, " ")}&nbsp; ${line()}</div>`).join("");
    return { body: `<div class="row"><div class="side" style="width:14em"><b>EXPLORER</b><p class="dim">src/<br>&nbsp; main.rs<br>&nbsp; config.rs<br>.env<br>Cargo.toml</p></div><div class="main"><p class="dim">.env</p><div id="flow">${lines}</div></div></div>` };
  },
  terminal(c) {
    const line = () => {
      const f = c.r();
      if (f < 0.12) return `<div>~/acme $ export ${pick(c.r, ["AWS_ACCESS_KEY_ID", "GITHUB_TOKEN", "API_KEY"])}=${c.span("key", apiKey(c.r), true)}</div>`;
      if (f < 0.24) return `<div>~/acme $ curl -H 'Authorization: Bearer ${c.span("key", apiKey(c.r), true)}' https://api.acme.dev/v1/me</div>`;
      if (f < 0.32) return `<div>~/acme $ mysql -u root -p${c.span("secret", secret(c.r), true)}</div>`;
      if (f < 0.46) { const n = c.nm(); return `<div class="dim">{"name":"${c.span("name", { text: n.join(" "), sub: "name" }, true)}","email":"${c.span("email", email(c.r, n), true)}","phone":"${c.span("phone", phone(c.r), true)}"}</div>`; }
      if (f < 0.52) return `<div>~/acme $ echo ${c.pii("card")}</div>`;
      if (f < 0.58) return `<div class="dim">${c.L("email")}</div>`;
      if (f < 0.72) return `<div class="dim">${c.dec("commit")} fix webhook retries (${c.dec("ticket")})</div>`;
      if (f < 0.8) return `<div class="dim">released ${c.dec("version")} at ${c.dec("time")}</div>`;
      if (f < 0.86) return `<div class="dim">shipment ${c.dec("tracking")} order ${c.dec("order")}</div>`;
      return pick(c.r, [`<div>~/acme $ cargo test</div>`, `<div class="dim">test result: ok. ${ri(c.r, 10, 400)} passed; 0 failed; finished in ${ri(c.r, 1, 9)}.${digits(c.r, 2)}s</div>`, `<div>~/acme $ git status</div>`, `<div class="dim">On branch main</div>`]);
    };
    return { body: `<div class="main"><div id="flow">${Array.from({ length: 90 }, line).join("")}</div></div>` };
  },
  sheet(c) {
    const cols = pick(c.r, [["name", "email", "phone", "id", "salary"], ["name", "email", "card", "order", "price"], ["name", "phone", "id", "date", "price"], ["name", "email", "phone", "ssn", "invoice"], ["email", "key", "ticket", "date"], ["name", "id", "card", "tracking"]]);
    const head = { name: "Name", email: "Email", phone: "Phone", id: "ID", salary: "Salary", card: "Card", order: "Order", price: "Total", date: "Date", ssn: "SSN", invoice: "Invoice", key: "API key", ticket: "Ticket", tracking: "Tracking" };
    const cell = (k, nm) => ({ name: () => c.span("name", { text: nm.join(" "), sub: "name" }, false), email: () => c.span("email", email(c.r, nm), false), phone: () => c.pii("phone"), id: () => c.pii("id"), salary: () => c.dec("price"), card: () => c.pii("card"), order: () => c.dec("order"), price: () => c.dec("price"), date: () => c.dec("date"), ssn: () => c.span("id", ssn(c.r), false), invoice: () => c.dec("invoice"), key: () => c.pii("key"), ticket: () => c.dec("ticket"), tracking: () => c.dec("tracking") }[k])();
    const rows = Array.from({ length: 80 }, () => { const nm = c.nm(); return `<tr>${cols.map((k) => `<td>${cell(k, nm)}</td>`).join("")}</tr>`; }).join("");
    return { body: `<div class="main"><h2>${pick(c.r, ["Employees", "Customers", "Payments", "Accounts"])} · December</h2><table><thead><tr>${cols.map((k) => `<th>${head[k]}</th>`).join("")}</tr></thead><tbody id="flow">${rows}</tbody></table></div>`, flow: "#flow" };
  },
  docs(c) {
    const paras = Array.from({ length: 40 }, (_, i) => (i % 6 === 0 ? `<h3>${pick(c.r, ["Getting access", "Support contacts", "Payments", "Release notes", "Security"])}</h3>` : `<p>${proseLine(c)} ${proseLine(c)}</p>`)).join("");
    return { body: `<div class="main" style="max-width:56em;margin:0 auto"><h1>Onboarding guide</h1><div id="flow">${paras}</div></div>` };
  },
  checkout(c) {
    const n = c.nm();
    const field = (label, inner) => `<div class="fld"><div class="dim">${label}</div><div class="field">${inner}</div></div>`;
    const pool = [() => field("Full name", c.span("name", { text: n.join(" "), sub: "name" }, false)), () => field("Email", c.span("email", email(c.r, n), false)), () => field("Phone", c.pii("phone")), () => field("Card number", c.pii("card")), () => field("Expiry · CVC", `${String(ri(c.r, 1, 12)).padStart(2, "0")}/${ri(c.r, 27, 32)} · ${digits(c.r, 3)}`), () => field("Billing address", `${c.dec("room")}, MG Road, Bengaluru ${ri(c.r, 560001, 560099)}`), () => field("Order", `${c.dec("order")} · ${c.dec("price")}`), () => field("Delivery", `${c.dec("date")} · ${c.dec("tracking")}`), () => field("Tax ID", c.pii("id")), () => field("Order total", c.dec("price"))];
    const items = [pool[0], pool[1], pool[2], pool[3], ...Array.from({ length: 30 }, () => pick(c.r, pool))].map((f) => f()).join("");
    return { body: `<div class="main"><h1>Checkout</h1><div id="flow" class="grid">${items}</div></div>` };
  },
  crm(c) {
    const card = () => {
      const n = c.nm();
      const rowsAll = [["Email", () => c.span("email", email(c.r, n), false)], ["Phone", () => c.pii("phone")], ["ID", () => c.pii("id")], ["Card", () => c.pii("card")], ["Last order", () => c.dec("order")], ["Invoice", () => c.dec("invoice")], ["Joined", () => c.dec("date")], ["Total", () => c.dec("price")], ["Note", () => proseLine(c)]];
      const rows = rowsAll.filter(() => c.r() < 0.6).map(([l, f]) => `<div class="kv"><span class="dim">${l}</span><span>${f()}</span></div>`).join("");
      return `<div class="card"><div class="who">${c.span("name", { text: n.join(" "), sub: "name" }, false)}</div>${rows}</div>`;
    };
    return { body: `<div class="main"><h2>Contacts</h2><div id="flow" class="cards">${Array.from({ length: 40 }, card).join("")}</div></div>` };
  },
  patient(c) {
    const sec = () => {
      const n = c.nm();
      const f = c.r();
      if (f < 0.55) return `<div class="card"><div class="who">${pick(c.r, ["Patient record", "Intake form", "Insurance"])}</div><div>${c.L("name")}</div><div>${c.L("id", "dob")}</div><div>${c.L("id", "mrn")}</div>${c.r() < 0.6 ? `<div>${c.L("id", "member")}</div>` : ""}${c.r() < 0.6 ? `<div>${c.L("phone")}</div>` : ""}${c.r() < 0.4 ? `<div>${c.L("email")}</div>` : ""}</div>`;
      if (f < 0.8) return `<div class="card"><div class="who">Visit ${c.dec("date")}</div><div>${c.dec("room")} · ${c.dec("time")}</div><div class="dim">Ref ${c.dec("order")} · ${c.dec("invoice")}</div><div>Dr. ${c.span("name", { text: n.join(" "), sub: "name" }, false)}</div></div>`;
      return `<div class="card"><div class="who">Notes</div><div>${proseLine(c)}</div><div class="dim">Billed ${c.dec("price")} · ${c.dec("tracking")}</div></div>`;
    };
    return { body: `<div class="main"><h2>Patient chart</h2><div id="flow" class="cards">${Array.from({ length: 40 }, sec).join("")}</div></div>` };
  },
};
const TNAMES = Object.keys(TEMPLATES);
const MONO_BIAS = { editor: 0.8, terminal: 0.9 };
const SERIF_BIAS = { docs: 0.35, email: 0.2 };

function pageHtml(t, fs, ff, body) {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
*{box-sizing:border-box} html,body{margin:0}
body{background:${t.bg};color:${t.text};font:${fs}px/${(1.3 + (fs % 4) * 0.08).toFixed(2)} ${ff};height:100vh;overflow:hidden;overflow-wrap:anywhere;white-space:pre-wrap}
.dim{color:${t.dim}} .row{display:flex} .side{width:15em;background:${t.panel};height:100vh;padding:1em;border-right:1px solid ${t.line};white-space:normal}
.main{flex:1;padding:1.2em 1.6em;overflow:hidden;white-space:normal} .msg{margin:0 0 .9em} .who{font-weight:700} p{margin:.5em 0}
table{border-collapse:collapse;width:100%} td,th{border:1px solid ${t.line};padding:.35em .7em;text-align:left;vertical-align:top}
.field{border:1px solid ${t.line};border-radius:6px;padding:.5em .7em;margin:.2em 0 .8em;background:${t.panel}} .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(22em,1fr));gap:0 1.5em}
.cards{display:flex;flex-wrap:wrap;gap:1em;align-items:flex-start} .card{border:1px solid ${t.line};background:${t.panel};border-radius:8px;padding:.8em 1em;width:22em}
.kv{display:flex;gap:.8em} .kv>.dim{width:5.5em;flex:none} h1,h2,h3{margin:0 0 .6em} .k{color:${t.accent}}
#flow div,#flow p{white-space:pre-wrap}</style></head><body>${body}</body></html>`;
}

// ---------- screens ----------
const WIDTHS = [1280, 1366, 1440, 1512, 1680, 1728, 1920, 2048, 2304, 2560];
function plan(index) {
  const r = rng(`${SEED}:${index}`);
  const template = TNAMES[index % TNAMES.length === 0 ? Math.floor(r() * TNAMES.length) : Math.floor(r() * TNAMES.length)];
  const w = pick(r, WIDTHS), h = Math.round(w * (r() < 0.5 ? 0.625 : 0.5625));
  const size = r() < 0.5 ? ri(r, 12, 16) : ri(r, 11, 28);
  const fr = r();
  const font = fr < (MONO_BIAS[template] ?? 0.12) ? "mono" : fr < (MONO_BIAS[template] ?? 0.12) + (SERIF_BIAS[template] ?? 0.12) ? "serif" : "system";
  const th = theme(r);
  const scale = r() < 0.5 ? 1 : 2;
  const ctx = makeCtx(r);
  const { body } = TEMPLATES[template](ctx, th);
  return { template, w, h, size, font, th, scale, html: pageHtml(th, size, FONTS[font], body) };
}

mkdirSync(OUT, { recursive: true });
const endpoint = execFileSync(SC, ["acquire", LEASE], { encoding: "utf8" }).trim().split("\n").pop();
const { chromium } = await import(PW);
const browser = await chromium.connectOverCDP(endpoint || "http://127.0.0.1:9333");
const ctxs = {}, pages = {};
const truth = {};
try {
  for (let i = START; i < START + COUNT; i++) {
    const p = plan(i);
    if (!ctxs[p.scale]) { ctxs[p.scale] = await browser.newContext({ viewport: { width: p.w, height: p.h }, deviceScaleFactor: p.scale }); pages[p.scale] = await ctxs[p.scale].newPage(); }
    const page = pages[p.scale];
    await page.setViewportSize({ width: p.w, height: p.h });
    await page.setContent(p.html);
    const found = await page.evaluate(() => {
      const flow = document.querySelector("#flow");
      // drop trailing content until it fits, so nothing planted is cut off at the bottom
      while (flow && flow.children.length > 1 && flow.getBoundingClientRect().bottom > innerHeight - 2) flow.lastElementChild.remove();
      const rect = (e) => [...e.getClientRects()].filter((r) => r.width > 0 && r.height > 0).map((r) => ({ x: +r.x.toFixed(2), y: +r.y.toFixed(2), w: +r.width.toFixed(2), h: +r.height.toFixed(2) }));
      const inside = (rs) => rs.length && rs.every((r) => r.y >= 0 && r.y + r.h <= innerHeight + 1 && r.x >= 0 && r.x + r.w <= innerWidth + 1);
      const items = [...document.querySelectorAll("[data-pii]")].map((e) => ({ text: e.textContent, kind: e.dataset.kind, sub: e.dataset.sub, labeled: e.dataset.lab === "1", rects: rect(e) })).filter((x) => inside(x.rects));
      const decoys = [...document.querySelectorAll("[data-decoy]")].map((e) => ({ text: e.textContent, sub: e.dataset.sub, rects: rect(e) })).filter((x) => inside(x.rects));
      return { items, decoys };
    });
    const file = `s${String(i).padStart(6, "0")}-${p.template}.png`;
    await page.screenshot({ path: `${OUT}/${file}` });
    truth[file] = { meta: { template: p.template, font: p.font, size: p.size, theme: p.th.name, scale: p.scale, w: p.w, h: p.h }, ...found };
  }
} finally {
  for (const c of Object.values(ctxs)) { try { await c.close(); } catch {} }
  try { await browser.close(); } catch {}
  try { execFileSync(SC, ["release", LEASE], { stdio: "ignore" }); } catch {}
}
writeFileSync(`${OUT}/truth.json`, JSON.stringify(truth));
const all = Object.values(truth);
console.log(`seed ${SEED} [${START}..${START + COUNT}): ${all.length} screens, ${all.reduce((a, s) => a + s.items.length, 0)} planted, ${all.reduce((a, s) => a + s.decoys.length, 0)} decoys -> ${OUT}`);
