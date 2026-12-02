// Opens the "Four flowers" tab, waits for all four bundled runs and screenshots
// the grid at the first bud stage, the closed bud, mid-opening and open.
// Run against a built viewer: npm run build && npx vite preview --port 4173
import { chromium } from "playwright-core";
const out = process.argv[2] ?? ".";
const base = process.env.URL ?? "http://localhost:4173";
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/opt/pw-browsers/chromium", args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
for (const [name, viewport] of [["desktop", { width: 1366, height: 768 }], ["phone", { width: 390, height: 844 }]]) {
  const page = await browser.newPage({ viewport });
  page.on("pageerror", (e) => console.log("ERR", String(e)));
  await page.goto(`${base}/?src=samples/flower_11_0.amb.txt`);
  await page.click("#tabGrid");
  await page.waitForFunction(() => window.automarkGrid?.loaded === 4, null, { timeout: 240000 });
  console.log(name, "labels:", await page.$$eval(".glabel", (els) => els.map((e) => e.textContent).join(" | ")));
  for (const t of [-1, 0, 0.4, 1]) {
    await page.evaluate((t) => window.automarkGrid.setClock(t), t);
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${out}/grid_${name}_${t}.png` });
  }
  // Play runs the shared clock forward.
  await page.evaluate(() => window.automarkGrid.setClock(-1));
  await page.click("#gridPlay");
  await page.waitForTimeout(1500);
  console.log(name, "after 1.5 s of play:", await page.textContent("#gridFrame"));
  await page.click("#tabOne");
  console.log(name, "back on one flower, grid hidden:", await page.$eval("#grid", (e) => e.hidden));
  await page.close();
}
await browser.close();
