// Screenshot the landing page. Usage: node shoot-site.mjs <outDir> [width] [height]
import { chromium } from "playwright-core";
const [out = "/tmp/veil-site", W = "1440", H = "900"] = process.argv.slice(2);
const browser = await chromium.connectOverCDP("http://127.0.0.1:9333");
const context = await browser.newContext({ viewport: { width: +W, height: +H }, deviceScaleFactor: 1 });
try {
  const page = await context.newPage();
  const errs = [];
  page.on("pageerror", (e) => errs.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errs.push(m.text()));
  await page.goto("http://127.0.0.1:8797/", { waitUntil: "networkidle" });
  await page.waitForTimeout(5200);
  await page.screenshot({ path: `${out}/hero-${W}.png` });
  // reveal everything for the full-page shot
  await page.evaluate(() => document.querySelectorAll(".sr").forEach((e) => e.classList.add("in")));
  await page.click(".card:nth-child(1) .flip");
  await page.click(".card:nth-child(2) .flip");
  const line = page.locator("#editLines .ln").nth(5);
  await line.scrollIntoViewIfNeeded();
  await page.waitForTimeout(800);
  await line.click({ button: "right" });
  await page.waitForTimeout(300);
  const box = await page.locator(".edit-demo").boundingBox();
  await page.screenshot({ path: `${out}/menu-${W}.png`, clip: { x: 0, y: box.y - 40, width: +W, height: Math.min(box.height + 80, 1000) } });
  await page.locator("#ctx button", { hasText: "Always hide this line" }).click();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}/full-${W}.png`, fullPage: true });
  console.log(errs.length ? "ERRORS:\n" + errs.join("\n") : "no console errors");
} finally {
  await context.close();
  await browser.close();
}
