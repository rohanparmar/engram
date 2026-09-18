import { mkdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    url: {
      type: "string",
      default: "http://127.0.0.1:5194/factory.html?study",
    },
    output: {
      type: "string",
      default:
        "/Users/rohanparmar/Desktop/videos/engram-dimensional/capture/study",
    },
    start: { type: "string", default: "0" },
    end: { type: "string", default: "360" },
    samples: { type: "string" },
    playwright: {
      type: "string",
      default:
        "/Users/rohanparmar/Desktop/videos/engram-swarm-v2/node_modules/playwright/index.mjs",
    },
  },
});
const { chromium } = await import(values.playwright);
const output = resolve(values.output);
await mkdir(output, { recursive: true });
const start = Number(values.start),
  end = Number(values.end);
if (
  !Number.isInteger(start) ||
  !Number.isInteger(end) ||
  start < 0 ||
  end <= start ||
  end > 2700
)
  throw new Error("Invalid frame range");
const browser = await chromium.launch({ channel: "chrome", headless: true });
const errors = [];
const began = performance.now();
try {
  const page = await browser.newPage({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: 1,
  });
  page.on("pageerror", (e) => {
    errors.push(e.message);
    console.error(e.message);
  });
  page.on("console", (message) => {
    if (message.type() === "info") console.log(message.text());
  });
  await page.goto(values.url);
  await page.waitForFunction(() => document.body.dataset.ready, undefined, {
    timeout: 180000,
  });
  const ready = await page.locator("body").getAttribute("data-ready");
  if (ready !== "true")
    throw new Error(await page.locator("#error").textContent());
  console.log(
    JSON.stringify({ ready, loadSeconds: (performance.now() - began) / 1000 }),
  );
  const evidence = await page.evaluate(() =>
    window.engramFactoryFilm.exportEvidence(),
  );
  await writeFile(resolve(output, "observation.json"), evidence.observation);
  await writeFile(
    resolve(output, "early-observation.json"),
    evidence.earlyObservation,
  );
  await writeFile(
    resolve(output, "inspection.json"),
    JSON.stringify(evidence.inspection) + "\n",
  );
  await writeFile(
    resolve(output, "feedback.json"),
    JSON.stringify(evidence.feedback, null, 2) + "\n",
  );
  await writeFile(resolve(output, "source-world.json"), evidence.sourceWorld);
  await writeFile(
    resolve(output, "registry.json"),
    JSON.stringify(evidence.registry, null, 2) + "\n",
  );
  await writeFile(
    resolve(output, "source-binding.json"),
    JSON.stringify({ sourceWorldSha256: evidence.sourceWorldSha256 }, null, 2) +
      "\n",
  );
  if (evidence.worldAsset)
    await writeFile(
      resolve(output, "world-asset.json"),
      JSON.stringify(evidence.worldAsset, null, 2) + "\n",
    );
  const times = values.samples
    ? values.samples.split(",").map(Number)
    : Array.from({ length: end - start }, (_, i) => (start + i) / 30);
  for (let i = 0; i < times.length; i++) {
    await page.evaluate((t) => window.engramFactoryFilm.seek(t), times[i]);
    await page.screenshot({
      path: resolve(
        output,
        values.samples
          ? `sample-${String(times[i]).replace(".", "_")}.png`
          : `frame-${String(start + i).padStart(5, "0")}.png`,
      ),
      type: "png",
    });
    if (i % 60 === 0)
      console.log(
        JSON.stringify({
          captured: i + 1,
          total: times.length,
          seconds: (performance.now() - began) / 1000,
        }),
      );
  }
  if (errors.length) throw new Error(errors.join("\n"));
  await writeFile(
    resolve(output, "capture.json"),
    JSON.stringify(
      {
        url: values.url,
        start,
        end,
        samples: values.samples ?? null,
        frames: times.length,
        width: 1920,
        height: 1080,
        fps: 30,
        browser: await browser.version(),
        seconds: (performance.now() - began) / 1000,
        errors,
      },
      null,
      2,
    ) + "\n",
  );
} finally {
  await browser.close();
}
