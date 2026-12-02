// Screenshots the open flower of each given flower JSON (or .amb.txt) from the side, above and close in.
// node checks/petals.mjs out_dir name=path.json [name=path.json ...]  (paths under public/)
import { chromium } from "playwright-core";
import { createServer } from "vite";
const [out, ...docs] = process.argv.slice(2);
const server = await createServer({ server: { port: 5197 }, logLevel: "error" });
await server.listen();
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/opt/pw-browsers/chromium", args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 800, height: 700 } });
page.on("pageerror", (e) => console.log("ERR", String(e)));
for (const d of docs) {
  const [name, src] = d.split("=");
  await page.goto(`http://localhost:5197/?src=${src}`);
  await page.waitForFunction(() => window.automark?.flower, null, { timeout: 180000 });
  await page.evaluate(() => { document.querySelectorAll("#panel, .panel, aside, #ui").forEach((e) => (e.style.display = "none")); });
  const last = await page.evaluate(() => window.automark.flower.frameCount - 1);
  await page.evaluate((t) => window.automark.setTime(t), last);
  for (const [tag, v] of [["side", [1, 0.25, 0.2, 1]], ["top", [0.05, 1, 0.3, 1]], ["near", [0.7, 0.6, 0.4, 0.55]]]) {
    await page.evaluate((v) => window.automark.view(...v), v);
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${out}/${name}_${tag}.png` });
  }
}
await browser.close(); await server.close();
