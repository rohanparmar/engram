/** Invoke from playwright-cli run-code with its already opened page. */
export async function captureFilm(page, { output, start = 0, end = 1080, url = 'http://127.0.0.1:5192/film.html?capture=1' }) {
  await page.setViewportSize({ width: 1920, height: 1080 });
  if (page.url() !== url) await page.goto(url);
  await page.waitForFunction(() => document.body.dataset.ready === 'true' && !!window.engramFilm);
  for (let frame = start; frame < end; frame++) {
    await page.evaluate(time => window.engramFilm.seek(time), frame / 30);
    await page.screenshot({ path: `${output}/frame-${String(frame).padStart(5, '0')}.jpg`, type: 'jpeg', quality: 97 });
  }
  return { start, end, frames: end - start, width: 1920, height: 1080, fps: 30 };
}
