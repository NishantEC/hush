// Aggregate veil-replay --jsonl output into markdown tables with 95% Wilson intervals.
//   node score-big.mjs a.jsonl [b.jsonl ...] [--title "text"] [--sub]
import { readFileSync } from "node:fs";
const files = process.argv.slice(2).filter((a, i, arr) => !a.startsWith("--") && arr[i - 1] !== "--title");
const title = process.argv.includes("--title") ? process.argv[process.argv.indexOf("--title") + 1] : files.join(", ");
const recs = files.flatMap((f) => readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)));
// the same screen may appear twice if a run was restarted: keep the last
const byFile = new Map(); for (const r of recs) byFile.set(r.file, r);
const screens = [...byFile.values()];

function wilson(k, n) { if (!n) return [0, 0]; const z = 1.96, p = k / n, d = 1 + z * z / n, c = p + z * z / (2 * n), m = z * Math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)); return [(c - m) / d, (c + m) / d]; }
const pc = (x) => (100 * x).toFixed(1);
const cell = (k, n) => { const [lo, hi] = wilson(k, n); return `${k}/${n} = ${pc(n ? k / n : 0)}% (${pc(lo)}–${pc(hi)})`; };
const items = screens.flatMap((s) => s.items.map((i) => ({ ...i, m: s.meta })));
const group = (arr, f) => { const m = new Map(); for (const x of arr) { const k = f(x); if (!m.has(k)) m.set(k, []); m.get(k).push(x); } return m; };
const table = (name, arr, f, order) => {
  const g = group(arr, f); const keys = order || [...g.keys()].sort();
  console.log(`\n**${name}**\n\n| ${name.split(" ").pop()} | recall (95% CI) |\n|---|---|`);
  for (const k of keys) if (g.has(k)) { const a = g.get(k); console.log(`| ${k} | ${cell(a.filter((x) => x.caught).length, a.length)} |`); }
};
const sizeB = (s) => (s <= 12 ? "11-12" : s <= 14 ? "13-14" : s <= 16 ? "15-16" : s <= 20 ? "17-20" : "21-28");
const widthB = (w) => (w < 1500 ? "1280-1440" : w < 1800 ? "1512-1728" : w < 2200 ? "1920-2048" : "2304-2560");
const ms = screens.map((s) => s.ms).sort((a, b) => a - b);
const q = (p) => ms[Math.min(ms.length - 1, Math.ceil(ms.length * p) - 1)] ?? 0;
const nonName = items.filter((i) => i.kind !== "name");
const fb = screens.flatMap((s) => s.false.map((f) => ({ ...f, m: s.meta })));

console.log(`### ${title}\n`);
console.log(`- screens: ${screens.length}, planted values: ${items.length}, decoys: ${screens.reduce((a, s) => a + (s.decoys || 0), 0)}`);
console.log(`- recall, all kinds: ${cell(items.filter((i) => i.caught).length, items.length)}`);
console.log(`- recall, without names: ${cell(nonName.filter((i) => i.caught).length, nonName.length)}`);
console.log(`- false blurs: ${fb.length} (${(fb.length / screens.length).toFixed(2)}/screen); other names hidden: ${screens.reduce((a, s) => a + s.names, 0)} (${(screens.reduce((a, s) => a + s.names, 0) / screens.length).toFixed(2)}/screen)`);
console.log(`- ms/screen: median ${q(0.5)}, p95 ${q(0.95)}`);
table("recall by kind", items, (i) => i.kind);
if (process.argv.includes("--sub")) table("recall by sub-kind", items, (i) => `${i.kind}/${i.sub}`);
table("recall by label", nonName, (i) => (i.labeled ? "labelled" : "unlabelled"));
table("recall (no names) by font size", nonName, (i) => sizeB(i.m.size), ["11-12", "13-14", "15-16", "17-20", "21-28"]);
table("recall (no names) by theme", nonName, (i) => i.m.theme);
table("recall (no names) by template", nonName, (i) => i.m.template);
table("recall (no names) by font", nonName, (i) => i.m.font);
table("recall (no names) by scale", nonName, (i) => `${i.m.scale}x`);
table("recall (no names) by width", nonName, (i) => widthB(i.m.w), ["1280-1440", "1512-1728", "1920-2048", "2304-2560"]);
for (const extra of ["track", "doc", "variant"]) if (items.some((i) => i.m[extra])) table(`recall (no names) by ${extra}`, nonName, (i) => String(i.m[extra]));
{
  const g = group(fb, (f) => f.decoy || "(not a decoy)");
  console.log(`\n**false blurs by decoy kind**\n\n| decoy | hidden | examples |\n|---|---|---|`);
  for (const [k, a] of [...g.entries()].sort((x, y) => y[1].length - x[1].length).slice(0, 12)) {
    const ex = [...new Set(a.map((f) => f.decoy_text || f.text))].slice(0, 3).map((t) => "`" + t.slice(0, 40).replace(/\|/g, "/") + "`").join(" ");
    console.log(`| ${k} | ${a.length} | ${ex} |`);
  }
  const cnt = group(screens.flatMap((s) => s.items), (i) => i.kind);
  const dd = screens.reduce((a, s) => a + (s.decoys || 0), 0);
  if (dd) { const hid = fb.filter((f) => f.decoy).length; console.log(`\ndecoys hidden: ${hid}/${dd} = ${pc(hid / dd)}%`); }
}
{
  const g = group(items.filter((i) => !i.caught && i.kind !== "name"), (i) => `${i.kind}/${i.sub}`);
  console.log(`\n**most missed sub-kinds (no names)**\n\n| kind/sub | missed | of |\n|---|---|---|`);
  const tot = group(nonName, (i) => `${i.kind}/${i.sub}`);
  for (const [k, a] of [...g.entries()].sort((x, y) => y[1].length - x[1].length).slice(0, 8)) console.log(`| ${k} | ${a.length} | ${tot.get(k).length} |`);
}
