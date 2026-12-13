// Shared value generators for the replay-set generators (seeded; no I/O).
// ---------- rng ----------
export function hash32(str) { let h = 1779033703 ^ str.length; for (let i = 0; i < str.length; i++) { h = Math.imul(h ^ str.charCodeAt(i), 3432918353); h = (h << 13) | (h >>> 19); } h = Math.imul(h ^ (h >>> 16), 2246822507); h = Math.imul(h ^ (h >>> 13), 3266489909); return (h ^= h >>> 16) >>> 0; }
export function rng(seedStr) { let a = hash32(seedStr); return () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }

// ---------- value generators ----------
export const FIRST = ["Priya", "Rohan", "Aarav", "Ananya", "Vikram", "Meera", "Arjun", "Kavya", "Sanjay", "Neha", "Rahul", "Divya", "Imran", "Fatima", "Karthik", "Lakshmi", "Jordan", "Emily", "Michael", "Sarah", "David", "Jessica", "Daniel", "Ashley", "Matthew", "Olivia", "Ethan", "Sophia", "Liam", "Chloe", "Oliver", "Amelia", "Harry", "Isla", "George", "Poppy", "Wei", "Mei", "Hiro", "Yuki", "Carlos", "Sofia", "Mateo", "Lucia", "Omar", "Layla", "Noah", "Grace", "Tomasz", "Ingrid", "Pierre", "Amara", "Kwame", "Zainab", "Samuel", "Hannah", "Marcus", "Tara", "Nikhil", "Pooja"];
export const LAST = ["Nair", "Mehta", "Sharma", "Iyer", "Reddy", "Kapoor", "Singh", "Gupta", "Bose", "Desai", "Carter", "Johnson", "Williams", "Brown", "Miller", "Davis", "Garcia", "Wilson", "Anderson", "Thomas", "Taylor", "Moore", "Jackson", "Martin", "Lee", "Thompson", "White", "Harris", "Clark", "Lewis", "Walker", "Hall", "Young", "Allen", "King", "Wright", "Scott", "Green", "Baker", "Adams", "Nelson", "Hill", "Campbell", "Mitchell", "Roberts", "Turner", "Phillips", "Evans", "Edwards", "Stewart", "Murphy", "Cooper", "Patel", "Khan", "Chen", "Tanaka", "Kim", "Okafor", "Silva", "Novak"];
export const DOMAINS = ["finlytics.io", "northwind-mail.com", "acme-payroll.co", "gmail.com", "outlook.com", "yahoo.com", "proton.me", "icloud.com", "stripe-demo.net", "initech.org", "globex.co.uk", "hooli.dev", "umbrella-health.org", "contoso.com", "wayne-enterprises.com", "tata-steel.in", "infosys.co.in"];
export const pick = (r, a) => a[Math.floor(r() * a.length)];
export const ri = (r, lo, hi) => lo + Math.floor(r() * (hi - lo + 1));
export const digits = (r, n) => Array.from({ length: n }, () => ri(r, 0, 9)).join("");
export const ALNUM = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
export const rstr = (r, n, set = ALNUM) => Array.from({ length: n }, () => set[Math.floor(r() * set.length)]).join("");
// strings that look like real keys: ensure at least one digit and one letter
export const rkey = (r, n, set = ALNUM) => { let s; do s = rstr(r, n, set); while (!/\d/.test(s) || !/[A-Za-z]/.test(s)); return s; };

export function luhnCheck(partial) { let sum = 0; const d = partial.split("").reverse().map(Number); d.forEach((x, i) => { if (i % 2 === 0) { x *= 2; if (x > 9) x -= 9; } sum += x; }); return (10 - (sum % 10)) % 10; }
export function cardNumber(r) {
  const t = pick(r, ["visa", "visa", "mc", "mc", "amex", "disc"]);
  let pre, len;
  if (t === "visa") { pre = "4"; len = 16; } else if (t === "mc") { pre = String(ri(r, 51, 55)); len = 16; } else if (t === "amex") { pre = pick(r, ["34", "37"]); len = 15; } else { pre = "6011"; len = 16; }
  const body = pre + digits(r, len - pre.length - 1);
  const n = body + luhnCheck(body);
  if (t === "amex") return { text: `${n.slice(0, 4)} ${n.slice(4, 10)} ${n.slice(10)}`, sub: "amex" };
  const f = r();
  const text = f < 0.7 ? n.replace(/(\d{4})(?=\d)/g, "$1 ") : f < 0.9 ? n.replace(/(\d{4})(?=\d)/g, "$1-") : n;
  return { text, sub: t };
}
// Verhoeff checksum (Aadhaar)
export const VD = [[0,1,2,3,4,5,6,7,8,9],[1,2,3,4,0,6,7,8,9,5],[2,3,4,0,1,7,8,9,5,6],[3,4,0,1,2,8,9,5,6,7],[4,0,1,2,3,9,5,6,7,8],[5,9,8,7,6,0,4,3,2,1],[6,5,9,8,7,1,0,4,3,2],[7,6,5,9,8,2,1,0,4,3],[8,7,6,5,9,3,2,1,0,4],[9,8,7,6,5,4,3,2,1,0]];
export const VP = [[0,1,2,3,4,5,6,7,8,9],[1,5,7,6,2,8,3,0,9,4],[5,8,0,3,7,9,6,1,4,2],[8,9,1,6,0,4,3,5,2,7],[9,4,5,3,1,2,6,8,7,0],[4,2,8,6,5,7,3,9,0,1],[2,7,9,3,8,0,6,4,1,5],[7,0,4,6,9,1,3,2,5,8]];
export const VINV = [0,4,3,2,1,5,6,7,8,9];
export function verhoeff(num) { let c = 0; const d = num.split("").reverse().map(Number); d.forEach((x, i) => { c = VD[c][VP[(i + 1) % 8][x]]; }); return VINV[c]; }
export function aadhaar(r) { const b = String(ri(r, 2, 9)) + digits(r, 10); const n = b + verhoeff(b); return { text: r() < 0.9 ? `${n.slice(0, 4)} ${n.slice(4, 8)} ${n.slice(8)}` : n, sub: "aadhaar" }; }
export function pan(r) { const L = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"; return { text: rstr(r, 3, L) + pick(r, "PCHFATBLJG".split("")) + rstr(r, 1, L) + digits(r, 4) + rstr(r, 1, L), sub: "pan" }; }
export function ssn(r) { let a; do a = ri(r, 1, 899); while (a === 666); const g = ri(r, 1, 99), s = ri(r, 1, 9999); const p = (n, w) => String(n).padStart(w, "0"); return { text: `${p(a, 3)}-${p(g, 2)}-${p(s, 4)}`, sub: "ssn" }; }
export function dob(r) { const d = ri(r, 1, 28), m = ri(r, 1, 12), y = ri(r, 1944, 2005); const p = (n) => String(n).padStart(2, "0"); const f = r(); return { text: f < 0.4 ? `${p(d)}/${p(m)}/${y}` : f < 0.7 ? `${y}-${p(m)}-${p(d)}` : `${p(d)} ${["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m - 1]} ${y}`, sub: "dob" }; }
export const mrn = (r) => ({ text: digits(r, ri(r, 6, 8)), sub: "mrn" });
export const member = (r) => ({ text: rstr(r, 3, "ABCDEFGHJKLMNPQRSTUVWXYZ") + digits(r, ri(r, 8, 10)), sub: "member" });
export function phone(r) {
  const k = pick(r, ["in", "in", "us", "us", "uk"]);
  if (k === "in") { const a = String(ri(r, 6, 9)) + digits(r, 4), b = digits(r, 5); const f = r(); return { text: f < 0.4 ? `+91 ${a} ${b}` : f < 0.6 ? `+91-${a}-${b}` : f < 0.8 ? `${a} ${b}` : `+91 ${a}${b}`, sub: "in" }; }
  if (k === "us") { const a = String(ri(r, 2, 9)) + digits(r, 2), b = String(ri(r, 2, 9)) + digits(r, 2), c = digits(r, 4); const f = r(); return { text: f < 0.3 ? `(${a}) ${b}-${c}` : f < 0.5 ? `+1 ${a} ${b} ${c}` : f < 0.75 ? `${a}-${b}-${c}` : f < 0.9 ? `${a}.${b}.${c}` : `+1 (${a}) ${b}-${c}`, sub: "us" }; }
  const m = "7" + digits(r, 3), n = digits(r, 6); const f = r();
  return { text: f < 0.45 ? `+44 ${m} ${n}` : f < 0.8 ? `0${m} ${n}` : `+44 20 ${digits(r, 4)} ${digits(r, 4)}`, sub: "uk" };
}
export const slug = (s) => s.toLowerCase();
export function email(r, nm) {
  const [f, l] = nm || [pick(r, FIRST), pick(r, LAST)];
  const form = pick(r, [`${slug(f)}.${slug(l)}`, `${slug(f)[0]}.${slug(l)}`, `${slug(f)}_${slug(l)}`, `${slug(f)}${slug(l)[0]}`, `${slug(f)}${ri(r, 1, 99)}`, `${slug(f)}.${slug(l)}+${pick(r, ["billing", "dev", "ops"])}`, `${slug(l)}${ri(r, 70, 99)}`]);
  return { text: `${form}@${pick(r, DOMAINS)}`, sub: "email" };
}
export function apiKey(r, want) {
  const k = want || pick(r, ["sk-live", "sk-proj", "sk_test", "ghp", "akia", "aiza"]);
  if (k === "sk-live") return { text: `sk-live-${rkey(r, ri(r, 20, 32))}`, sub: "sk" };
  if (k === "sk-proj") return { text: `sk-proj-${rkey(r, ri(r, 32, 48), ALNUM + "_-")}`, sub: "sk" };
  if (k === "sk_test") return { text: `sk_test_${rkey(r, 24)}`, sub: "sk" };
  if (k === "ghp") return { text: `ghp_${rkey(r, 36)}`, sub: "ghp" };
  if (k === "akia") return { text: `AKIA${rkey(r, 16, "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567")}`, sub: "akia" };
  return { text: `AIza${rkey(r, 35, ALNUM + "_-")}`, sub: "aiza" };
}
export const WORDS = ["Correct", "Horse", "Battery", "Staple", "Sunset", "Maple", "Falcon", "River", "Copper", "Tiger", "Orange", "Winter"];
export function secret(r) {
  const f = r();
  if (f < 0.55) { let s; do s = rstr(r, ri(r, 8, 14), ALNUM + "!@#$%&*_-+?"); while (!/\d/.test(s) || !/[A-Za-z]/.test(s)); return { text: s, sub: "random" }; }
  if (f < 0.8) return { text: `${pick(r, WORDS)}-${pick(r, WORDS)}-${ri(r, 1, 99)}${pick(r, "!#$%".split(""))}`, sub: "phrase" };
  return { text: rkey(r, ri(r, 20, 32)), sub: "token" };
}

// decoys: things that look a bit like PII but are not
export const MON = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export const DECOY = {
  order: (r) => pick(r, [() => `ORD-${digits(r, 8)}`, () => `Order #${digits(r, 6)}`, () => `#A-${digits(r, 5)}`, () => `Order ${digits(r, 4)}-${digits(r, 4)}`])(),
  date: (r) => pick(r, [() => `${MON[ri(r, 0, 11)]} ${ri(r, 1, 28)}, 2026`, () => `2026-${String(ri(r, 1, 12)).padStart(2, "0")}-${String(ri(r, 1, 28)).padStart(2, "0")}`, () => `${String(ri(r, 1, 28)).padStart(2, "0")}/${String(ri(r, 1, 12)).padStart(2, "0")}/2026`, () => `Tue, ${MON[ri(r, 0, 11)]} ${ri(r, 1, 28)}`])(),
  time: (r) => pick(r, [() => `${ri(r, 1, 12)}:${String(ri(r, 0, 59)).padStart(2, "0")} ${pick(r, ["AM", "PM"])}`, () => `${String(ri(r, 0, 23)).padStart(2, "0")}:${String(ri(r, 0, 59)).padStart(2, "0")}:${String(ri(r, 0, 59)).padStart(2, "0")}`, () => `2026-${String(ri(r, 1, 12)).padStart(2, "0")}-${String(ri(r, 1, 28)).padStart(2, "0")} ${String(ri(r, 0, 23)).padStart(2, "0")}:${String(ri(r, 0, 59)).padStart(2, "0")}:${String(ri(r, 0, 59)).padStart(2, "0")}`])(),
  version: (r) => pick(r, [() => `v${ri(r, 0, 20)}.${ri(r, 0, 30)}.${ri(r, 0, 20)}`, () => `${ri(r, 10, 19)}.${ri(r, 0, 6)}.${ri(r, 0, 9)}`, () => `v${ri(r, 1, 4)}.${ri(r, 0, 9)}.${ri(r, 0, 9)}-rc.${ri(r, 1, 4)}`])(),
  commit: (r) => pick(r, [() => rstr(r, 7, "0123456789abcdef"), () => rstr(r, 8, "0123456789abcdef"), () => rstr(r, 12, "0123456789abcdef")])(),
  invoice: (r) => pick(r, [() => `INV-${ri(r, 1000, 9999)}`, () => `INV-2026-${digits(r, 5)}`, () => `Invoice #${digits(r, 6)}`])(),
  room: (r) => pick(r, [() => `Room ${ri(r, 1, 30)}${pick(r, "ABCD".split(""))}`, () => `Rm ${ri(r, 100, 2400)}`, () => `Floor ${ri(r, 1, 40)}, Suite ${ri(r, 100, 999)}`])(),
  price: (r) => pick(r, [() => `$${ri(r, 1, 9)},${digits(r, 3)}.${digits(r, 2)}`, () => `₹${ri(r, 1, 9)},${digits(r, 2)},${digits(r, 3)}.00`, () => `£${ri(r, 5, 499)}.${digits(r, 2)}`, () => `€${ri(r, 5, 999)}.${digits(r, 2)}`, () => `$${ri(r, 5, 99)}.99`])(),
  tracking: (r) => pick(r, [() => `1Z${rstr(r, 3, "ABCDEFGHJKLMNPQRSTUVWXYZ0123456789")}${digits(r, 3)}${digits(r, 10)}`, () => `TRK-${digits(r, 10)}`, () => `${digits(r, 12)}`, () => `AWB ${digits(r, 3)}-${digits(r, 8)}`])(),
  ticket: (r) => pick(r, [() => `${pick(r, ["PAY", "ENG", "OPS", "WEB"])}-${ri(r, 100, 9999)}`, () => `PR #${ri(r, 100, 4999)}`, () => `Build #${ri(r, 100, 9999)}`])(),
};
export const DECOY_KINDS = Object.keys(DECOY);

// ---------- themes ----------
export const hsl = (h, s, l) => { s /= 100; l /= 100; const k = (n) => (n + h / 30) % 12, a = s * Math.min(l, 1 - l), f = (n) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1))); const x = (v) => Math.round(v * 255).toString(16).padStart(2, "0"); return `#${x(f(0))}${x(f(8))}${x(f(4))}`; };
export const lum = (hex) => { const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; };
export function theme(r) {
  const f = r();
  if (f < 0.28) { const bg = pick(r, ["#ffffff", "#ffffff", "#fafafa", "#f6f8fa"]); return { name: "light", bg, panel: "#f4f5f7", text: pick(r, ["#1d1c1d", "#24292f", "#111111"]), dim: "#616061", line: "#e1e2e4", accent: "#1264a3" }; }
  if (f < 0.56) { const bg = pick(r, ["#1a1d21", "#0d1117", "#1e1e1e", "#282c34"]); return { name: "dark", bg, panel: "#222529", text: pick(r, ["#d1d2d3", "#c9d1d9", "#d4d4d4"]), dim: "#9a9b9e", line: "#35373b", accent: "#4a9eff" }; }
  if (f < 0.68) return { name: "lowc-light", bg: pick(r, ["#f2f3f5", "#eceef1"]), panel: "#e8eaed", text: pick(r, ["#8a8e96", "#80848c", "#9298a0"]), dim: "#a8acb3", line: "#dcdfe3", accent: "#8aa4c4" };
  if (f < 0.80) return { name: "lowc-dark", bg: pick(r, ["#1b1d22", "#16181c"]), panel: "#202329", text: pick(r, ["#6f7480", "#656a76", "#777c88"]), dim: "#4d515b", line: "#2a2d34", accent: "#58729a" };
  const h = ri(r, 0, 359), s = ri(r, 45, 90), l = ri(r, 22, 62), bg = hsl(h, s, l);
  const white = lum(bg) < 0.28, text = white ? "#ffffff" : "#101010";
  return { name: "color", bg, panel: hsl(h, s, Math.max(8, Math.min(92, l + (white ? -8 : 8)))), text, dim: white ? "#e6e6ee" : "#262626", line: hsl(h, s, l + (white ? 12 : -12)), accent: white ? "#ffe9a8" : "#0a2a66" };
}
export const FONTS = { system: `-apple-system,"Helvetica Neue",Helvetica,Arial,sans-serif`, serif: `Georgia,"Times New Roman",serif`, mono: `Menlo,"SF Mono",Monaco,monospace` };

// ---------- content ----------
export const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
export function makeCtx(r) {
  const nm = () => [pick(r, FIRST), pick(r, LAST)];
  const gen = {
    email: () => email(r), phone: () => phone(r), card: () => cardNumber(r), key: () => apiKey(r), secret: () => secret(r), name: () => ({ text: nm().join(" "), sub: "name" }),
    id: () => pick(r, [aadhaar, pan, ssn])(r),
  };
  const span = (kind, v, lab) => `<span data-pii data-kind="${kind}" data-sub="${v.sub}" data-lab="${lab ? 1 : 0}">${esc(v.text)}</span>`;
  const LABELS = {
    email: ["Email: ", "E-mail: ", "email: ", "Contact email: "], phone: ["Phone: ", "Mobile: ", "Tel: ", "phone: "], card: ["Card: ", "Card number: ", "Card no: "],
    key: ["API key: ", "api_key=", "key: ", "API_KEY="], secret: ["password: ", "Password: ", "pwd=", "token: ", "secret: ", "DB_PASSWORD="],
    name: ["Name: ", "Patient: ", "Patient name: ", "Full name: "],
    aadhaar: ["Aadhaar: ", "Aadhaar No: ", "Aadhaar "], pan: ["PAN: ", "PAN ", "PAN No: "], ssn: ["SSN: ", "SSN ", "Social Security: "], dob: ["DOB: ", "Date of birth: "], mrn: ["MRN: "], member: ["Member ID: "],
  };
  const c = {
    r, nm, gen, span, esc,
    // value in running text, no label
    pii: (kind) => { const v = gen[kind](); return span(kind === "id" ? "id" : kind === "key" ? "key" : kind, v, false); },
    // label then value on the same line
    L: (kind, sub) => {
      let v; let lk = kind;
      if (kind === "id") { v = sub ? { aadhaar, pan, ssn, dob, mrn, member }[sub](r) : pick(r, [aadhaar, pan, ssn, dob, mrn, member])(r); lk = v.sub; } else v = gen[kind]();
      return `${esc(pick(r, LABELS[lk]))}${span(kind, v, true)}`;
    },
    dec: (k) => { const kind = k || pick(r, DECOY_KINDS); const t = DECOY[kind](r); return `<span data-decoy data-sub="${kind}">${esc(t)}</span>`; },
  };
  return c;
}

export const FILLER = ["Thanks, that works for me.", "Let's sync on this after lunch.", "Looks good to me, shipping it.", "Can you take a look when you get a minute?", "I'll update the doc tonight.", "The deploy finished without errors.", "Moving this to next sprint.", "Please review before Friday.", "Customer was happy with the fix.", "We should add a test for that.", "Rolling back until we know more.", "Agreed, let's keep it simple.", "Standup notes are in the channel.", "Reminder: the offsite is next week.", "Can we get this approved today?"];
export function proseLine(c) {
  const f = c.r();
  const P = (k) => c.pii(k), L = (k, s) => c.L(k, s), D = (k) => c.dec(k);
  const piiPool = [
    () => `Can someone check the refund for ${P("email")}? They called from ${P("phone")}.`,
    () => `Staging key if you need it: ${P("key")}`, () => `Test card for QA: ${P("card")}, any CVC.`, () => L("secret"), () => L("email"), () => L("phone"), () => L("card"), () => L("key"),
    () => `Customer ${P("name")} wants a callback on ${P("phone")}.`, () => `Hi ${P("name")}, thanks for reaching out.`, () => `${P("name")} replied about ${D("order")}.`,
    () => `${L("id")} - please verify.`, () => `Her ${L("id", "pan")} is on file.`, () => `Send it to ${P("email")} and cc ${P("email")}.`,
    () => `ID ${P("id")} was checked against ${D()}.`, () => `${L("name")}`, () => `Reach out on ${P("phone")} or ${P("phone")}.`,
    () => `Token rotated: ${P("key")} (old one expired ${D("date")})`,
  ];
  const decoyPool = [() => `${D()} should fix the webhook. ${D()} is up.`, () => `Order ${D("price")} was charged on ${D("date")}.`, () => `${D("invoice")} is ready, ${D("price")} due.`, () => `Shipped, tracking ${D("tracking")}.`, () => `Meet in ${D("room")} at ${D("time")}.`, () => `Released ${D("version")} (commit ${D("commit")}).`, () => `${D("ticket")} / ${D("order")} closed on ${D("date")}.`, () => `Delivery ${D("date")} ${D("time")}, ${D("tracking")}.`];
  if (f < 0.45) return pick(c.r, piiPool)();
  if (f < 0.75) return pick(c.r, decoyPool)();
  return pick(c.r, FILLER);
}

